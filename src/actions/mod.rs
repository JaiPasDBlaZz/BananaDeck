pub mod brush;
pub mod dial;
pub mod editor;
pub mod mode;
pub mod operator;
pub mod radial;
pub mod script;
pub mod shortcut;
pub mod slot;

/// Settings of an action that has none: the host sends `{}`, which `()` rejects.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct NoSettings {}
