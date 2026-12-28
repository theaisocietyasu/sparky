// every call to the engine goes through this file. so cookies, json and errors are solved once, and
// the files that name the routes stay one line per route.

const JSON_HEADERS = { "Content-Type": "application/json" };

/** What the page says when the engine can not be reached. */
const UNREACHABLE = "Sparky is not reachable right now";

type Method = "GET" | "POST" | "PUT" | "DELETE";

/** A refused or failed engine call. */
export class EngineError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

/** The engine origin the page talks to, or empty when the build has none. */
export const engineUrl = () => (import.meta.env.VITE_ENGINE_URL ?? "").replace(/\/$/, "");

/** Whether a call failed with this status. */
export const hasStatus = (error: unknown, status: number) => error instanceof EngineError && error.status === status;

/** A failed call in words: the page's own words for a status it knows, else what the engine said. */
export const describeError = (error: unknown, wording: Record<number, string>) => {
  if (error instanceof EngineError) return wording[error.status] ?? error.message;
  return `${UNREACHABLE}.`;
};

/** Calls a route and reads its JSON answer, throwing on a refusal. */
export const requestJson = async <T>(method: Method, path: string, body?: unknown): Promise<T> => {
  const response = await send(method, path, body);
  if (!response.ok) throw await readFailure(response);
  return (await response.json()) as T;
};

/** Calls a route that answers with no body, throwing on a refusal. */
export const requestEmpty = async (method: Method, path: string, body?: unknown) => {
  const response = await send(method, path, body);
  if (!response.ok) throw await readFailure(response);
};

/** Calls a route that keeps the connection open and answers bit by bit. */
export const requestStream = async (path: string, body: unknown, signal?: AbortSignal) => {
  const response = await send("POST", path, body, signal);
  if (!response.ok || !response.body) throw await readFailure(response);
  return response.body;
};

const send = (method: Method, path: string, body?: unknown, signal?: AbortSignal) =>
  fetch(`${engineUrl()}${path}`, {
    method,
    credentials: "include",
    headers: body === undefined ? undefined : JSON_HEADERS,
    body: body === undefined ? undefined : JSON.stringify(body),
    signal,
  });

// turn any bad reply into one sentence a person can read. three shapes can come back: json with
// an error, plain text, or a whole html page from some proxy in front of us. nobody wants to see
// raw html in a chat.
const readFailure = async (response: Response) => {
  const text = await response.text().catch(() => "");
  const message = readErrorField(text) ?? text;
  if (isHtml(message)) return new EngineError(response.status, `${UNREACHABLE} (${response.status}).`);
  return new EngineError(response.status, message || response.statusText);
};

const readErrorField = (text: string) => {
  try {
    return (JSON.parse(text) as { error?: string }).error;
  } catch {
    return undefined;
  }
};

const isHtml = (text: string) => /^\s*<(!doctype|html)/i.test(text);
