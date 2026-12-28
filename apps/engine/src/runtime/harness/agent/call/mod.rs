//! One model call: thinking decision, request, span, retries, streamed relay, thought split out.

// how to read it, in the order things happen:
//
// answer     one step wants a reply: think or not? call, and once more if the thinking ate it all
// thinking   the rules for "think or not"
// attempt    the call itself, with retries (retry says how long we wait between them)
// request    what we send, spans is what we write down about it
// relay      the reply coming in piece by piece, draft decides when a piece is ready to show
// thought    splits what the model thought from what it said

mod answer;
mod attempt;
pub mod draft;
mod relay;
mod request;
pub mod retry;
mod spans;
pub mod thinking;
pub mod thought;

pub(super) use spans::record_reply;
