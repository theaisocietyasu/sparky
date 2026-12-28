//! Discord sign-in for the web page: login, callback, me and logout.

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::{AeadCore, OsRng};
use chrono::Utc;
use url::Url;

use crate::core::traits::identity::DiscordIdentity;
use crate::core::types::http::web::{
    ADMINISTRATOR, DiscordUser, GuildAccess, MANAGE_GUILD, MeResponse, Session,
};
use crate::routes::failure::{Handled, refuse};
use crate::routes::gate::session::{cookie_header, read_cookie};
use crate::routes::gate::{WebAuth, is_same_secret};

/// How long a sign-in may take between login and callback, in seconds.
const STATE_SECS: i64 = 600;

/// What the sign-in routes read.
#[derive(Clone)]
pub struct WebState {
    /// Turns a Discord code into the account and its guilds.
    pub identity: Arc<dyn DiscordIdentity>,
    /// Seals and opens sessions.
    pub auth: WebAuth,
    /// Discord application id.
    pub client_id: String,
    /// The Discord page a student signs in on.
    pub authorize_url: String,
    /// Public URL of this engine, no trailing slash.
    pub public_url: String,
    /// The guild a student must be a member of.
    pub guild_id: String,
    /// Role name given to a member who may manage the guild, as the bot gives it.
    pub capability: String,
    /// How long a session lasts, in seconds.
    pub session_secs: i64,
}

impl WebState {
    /// Name of the cookie that carries the sign-in state.
    fn state_cookie(&self) -> String {
        format!("{}_state", self.auth.cookie_name)
    }

    /// Path of the sign-in routes as the browser sees them, under the path of the public URL.
    fn state_path(&self) -> String {
        let base = Url::parse(&self.public_url)
            .map_or_default(|url| url.path().trim_end_matches('/').to_owned());
        format!("{base}/web")
    }

    /// Where Discord sends the student back.
    fn redirect_uri(&self) -> String {
        format!("{}/web/callback", self.public_url)
    }

    /// The Discord page to sign in on, carrying state so it comes back with the student.
    fn sign_in_url(&self, state: &str) -> Result<Url, url::ParseError> {
        Url::parse_with_params(
            &self.authorize_url,
            &[
                ("response_type", "code"),
                ("client_id", self.client_id.as_str()),
                ("scope", "identify guilds"),
                ("redirect_uri", self.redirect_uri().as_str()),
                ("state", state),
                ("prompt", "none"),
            ],
        )
    }

    /// A redirect to the page, with signin set to outcome, clearing the state cookie.
    fn back(&self, outcome: &str) -> Response {
        let mut response = redirect(&format!("{}/chat?signin={outcome}", self.auth.site));
        let cleared = cookie_header(&self.state_cookie(), "", &self.state_path(), 0);
        append_cookie(&mut response, &cleared);
        response
    }

    /// The session of a guild member. Someone who may manage the guild gets the write role.
    fn session_for(&self, user: DiscordUser, guild: &GuildAccess) -> Session {
        // permissions are one big number where every bit is one permission. & keeps only the bits
        // we ask for.
        let may_manage = guild.permissions & (MANAGE_GUILD | ADMINISTRATOR) != 0;
        let roles = if may_manage {
            vec![self.capability.clone()]
        } else {
            Vec::new()
        };
        Session {
            user_id: user.id,
            name: user.name,
            roles,
            expires_at: Utc::now().timestamp() + self.session_secs,
        }
    }
}

/// The sign-in routes.
pub fn routes(state: WebState) -> Router {
    Router::new()
        .route("/web/login", get(login))
        .route("/web/callback", get(callback))
        .route("/web/me", get(me))
        .route("/web/logout", post(logout))
        .with_state(state)
}

// we send a random value to discord and also put it in a cookie. when the student comes back both
// have to match. otherwise somebody could send you a link that signs you in to their account.
/// Sends the student to Discord with a fresh state value held in a short-lived cookie.
async fn login(State(state): State<WebState>) -> Handled {
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let value = URL_SAFE_NO_PAD.encode(nonce);
    let url = state.sign_in_url(&value).map_err(|_| {
        refuse(
            StatusCode::INTERNAL_SERVER_ERROR,
            "sign-in is misconfigured",
        )
    })?;
    let mut response = redirect(url.as_str());
    let held = cookie_header(
        &state.state_cookie(),
        &value,
        &state.state_path(),
        STATE_SECS,
    );
    append_cookie(&mut response, &held);
    Ok(response)
}

/// Checks the state, reads the Discord account, and signs a guild member in.
async fn callback(
    State(state): State<WebState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let sent = query.get("state").map_or_default(String::as_str);
    let held = read_cookie(&headers, &state.state_cookie()).unwrap_or_default();
    if sent.is_empty() || !is_same_secret(sent.as_bytes(), held.as_bytes()) {
        return state.back("expired");
    }
    let Some(code) = query.get("code").filter(|code| !code.is_empty()) else {
        return state.back("cancelled");
    };
    let user = match state.identity.sign_in(code, &state.redirect_uri()).await {
        Ok(user) => user,
        Err(error) => {
            tracing::warn!(%error, "web sign-in failed");
            return state.back("failed");
        }
    };
    // having a discord account is not enough, you have to be in our server.
    let ours = user.guilds.iter().find(|guild| guild.id == state.guild_id);
    let Some(guild) = ours.cloned() else {
        tracing::info!(user = %user.id, "web sign-in refused: not a member of the guild");
        return state.back("not_member");
    };
    let session = state.session_for(user, &guild);
    let Some(sealed) = state.auth.seal(&session) else {
        return state.back("failed");
    };
    tracing::info!(user = %session.user_id, "web sign-in");
    let mut response = state.back("ok");
    let kept = cookie_header(&state.auth.cookie_name, &sealed, "/", state.session_secs);
    append_cookie(&mut response, &kept);
    response
}

/// The signed-in student, or 401.
async fn me(State(state): State<WebState>, headers: HeaderMap) -> Handled {
    let session = state
        .auth
        .session(&headers)
        .ok_or_else(|| refuse(StatusCode::UNAUTHORIZED, "not signed in"))?;
    let student = MeResponse {
        user_id: session.user_id,
        name: session.name,
        roles: session.roles,
        expires_at: session.expires_at,
    };
    Ok(Json(student).into_response())
}

/// Ends the session. Only the site may ask.
async fn logout(State(state): State<WebState>, headers: HeaderMap) -> Handled {
    if !state.auth.is_from_site(&headers) {
        return Err(refuse(StatusCode::FORBIDDEN, "wrong origin"));
    }
    let mut response = StatusCode::NO_CONTENT.into_response();
    let cleared = cookie_header(&state.auth.cookie_name, "", "/", 0);
    append_cookie(&mut response, &cleared);
    Ok(response)
}

/// A 303 to url.
fn redirect(url: &str) -> Response {
    (StatusCode::SEE_OTHER, [(header::LOCATION, url.to_owned())]).into_response()
}

/// Adds one Set-Cookie header.
fn append_cookie(response: &mut Response, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
}
