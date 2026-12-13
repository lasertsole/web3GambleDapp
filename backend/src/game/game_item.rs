use std::any::Any;
use std::fmt::Debug;

/// 游戏物品 trait
pub trait GameItem: Debug + Any + Send + Sync {
    fn as_any(&self) -> &dyn Any;
}