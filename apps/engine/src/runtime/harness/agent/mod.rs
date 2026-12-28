//! The agent loop: model call, policy, tools, repeated until done, error, cancel, or a limit.

// okay so this is the heart of sparky. an agent is basically just a loop: we show the model the
// conversation and a list of tools, it either answers or asks for a tool, we run the tool, paste
// the result back, and ask again.
//
// model -> tool calls? -> run them -> model -> ... -> answer
//
// so why is this a whole folder if its just a loop? because the loop is the easy part. most of
// the code here is about when to stop, since a model left alone will happily search forever.
//
// how to read it, in the order things happen:
//
// build      what an agent is made of
// turn       one request from start to end, the loop is in here
// inputs     what we load before the first model call (history, memories), uploads for files
// step       one pass of the loop
// prompt     what the model gets to see, call is how we ask it
// authorize  may this tool call run? execute runs the ones that may
// limits     when to stop, send_back is the second chance before we believe an answer
// conclude   save the turn and build the answer

mod authorize;
mod build;
pub mod call;
mod conclude;
mod execute;
pub mod ground;
mod guard;
mod inputs;
mod limits;
pub mod prompt;
mod run;
mod send_back;
mod spans;
mod step;
pub mod task;
mod turn;
pub mod uploads;

pub use build::{Agent, AgentDeps};
pub use prompt::PromptText;
