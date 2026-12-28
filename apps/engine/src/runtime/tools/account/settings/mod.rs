//! settings and disconnect: the student changes their own Sparky settings by asking in chat.

// change       the settings tool: reads what the model asked for and picks the action
// disconnect   the tool that unlinks an account, on its own because it needs a yes
// stores       where the settings are, and every way to read or write them

mod change;
mod disconnect;
mod stores;

use std::sync::Arc;

use crate::core::traits::tools::Tool;

pub use change::SettingsTool;
pub use disconnect::DisconnectTool;
pub use stores::SettingsStores;

/// The settings tools over stores, or none when no setting can be changed.
pub fn tools(stores: SettingsStores) -> Vec<Arc<dyn Tool>> {
    let has_accounts = !stores.account_names().is_empty();
    if stores.nudges.is_none() && !has_accounts {
        return Vec::new();
    }
    let mut tools: Vec<Arc<dyn Tool>> = vec![Arc::new(SettingsTool::new(stores.clone()))];
    if has_accounts {
        tools.push(Arc::new(DisconnectTool::new(stores)));
    }
    tools
}
