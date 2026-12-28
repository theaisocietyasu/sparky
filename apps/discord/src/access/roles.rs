//! Role names and permission bits a member carries into the engine.

use std::collections::HashMap;

use serenity::all::{Permissions, RoleId};

/// Whether the Discord permissions of a member let them ask for write-side tools.
pub(crate) fn can_write(permissions: Permissions) -> bool {
    permissions.intersects(Permissions::MANAGE_GUILD | Permissions::ADMINISTRATOR)
}

// someone could make a role that is literally called MANAGE_GUILD. so we throw that name out of
// the list first and only add it ourselves, if the real permission bit is there.
/// Guild role plus capability when Discord permissions grant it; a role name alone grants nothing.
pub(crate) fn authorized_roles(
    names: impl IntoIterator<Item = String>,
    permissions: Option<Permissions>,
    capability: &str,
) -> Vec<String> {
    let mut roles: Vec<String> = names
        .into_iter()
        .filter(|name| name != capability)
        .collect();
    if permissions.is_some_and(can_write) {
        roles.push(capability.to_owned());
    }
    roles
}

// a members permissions = everything @everyone can do + everything each of their roles can do.
// or-ing the bits together is exactly that. the owner can do everything without any role.
/// Permissions of a member: all bits for the owner, else union of everyone role and roles held.
pub(crate) fn member_permissions(
    everyone: RoleId,
    held: &[RoleId],
    bits: &HashMap<RoleId, Permissions>,
    owner: bool,
) -> Permissions {
    if owner {
        return Permissions::all();
    }
    std::iter::once(&everyone)
        .chain(held)
        .filter_map(|id| bits.get(id))
        .fold(Permissions::empty(), |all, bits| all | *bits)
}
