// the browser never talks to the engine directly. it calls the site, and the site passes it on:
//
// browser -> sparky site /api/engine/... -> engine
//
// but why the extra hop? cookies. the engine lives on another domain, and browsers dont like cookies
// from other domains (third party). through the site its all one origin, so sign in just works.

/** Path prefix the site serves the engine under. */
export const PREFIX = "/api/engine";

/** Query key the Vercel rewrite puts the engine path in. */
export const PATH_KEY = "__path";

/** Response headers that describe the upstream transfer, not the body the proxy sends. */
const HOP = ["connection", "content-encoding", "content-length", "keep-alive", "transfer-encoding"];

/** Request headers the proxy sets itself or must not pass on. */
const DROP = ["connection", "host", "content-length"];

/** The engine URL for a request to the site, or null when the path leaves the prefix. */
export const target = (url: URL, engine: string): string | null => {
  const query = new URLSearchParams(url.search);
  const rewritten = query.get(PATH_KEY);
  query.delete(PATH_KEY);
  let path: string;
  if (rewritten !== null) {
    path = `/${rewritten.replace(/^\/+/, "")}`;
  } else if (url.pathname === PREFIX || url.pathname.startsWith(`${PREFIX}/`)) {
    path = url.pathname.slice(PREFIX.length) || "/";
  } else {
    return null;
  }
  // no "..", so nobody can climb out of the path we meant to open.
  if (path.split("/").some((part) => part === ".." || part === ".")) return null;
  const rest = query.toString();
  return `${engine.replace(/\/$/, "")}${path}${rest ? `?${rest}` : ""}`;
};

/** Sends a site request to the engine and streams the answer back, redirects and cookies included. */
export const forward = async (
  request: Request,
  engine: string | undefined,
  send: typeof fetch = fetch,
): Promise<Response> => {
  if (!engine) return new Response("the engine is not set up", { status: 503 });
  const url = target(new URL(request.url), engine);
  if (!url) return new Response("not found", { status: 404 });
  const headers = new Headers(request.headers);
  for (const name of DROP) headers.delete(name);
  const hasBody = request.method !== "GET" && request.method !== "HEAD";
  let upstream: Response;
  try {
    upstream = await send(url, {
      method: request.method,
      headers,
      body: hasBody ? request.body : undefined,
      // sign in is a chain of redirects, and the BROWSER has to follow them because it has to end
      // up on discords page. if we followed them here, we would log in our own server and not the
      // student.
      redirect: "manual",
      ...(hasBody ? { duplex: "half" } : {}),
    } as RequestInit);
  } catch {
    return new Response("the engine is not reachable", { status: 502 });
  }
  // some headers describe that one connection and not the content. fetch already unzipped the
  // body, so if we kept "content-encoding: gzip" the browser would try to unzip it a second time.
  const out = new Headers(upstream.headers);
  for (const name of HOP) out.delete(name);
  // body goes through as a stream, we dont wait for it. so progress still shows up live.
  return new Response(upstream.body, { status: upstream.status, statusText: upstream.statusText, headers: out });
};
