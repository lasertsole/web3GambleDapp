use std::hash::Hash;
use std::sync::{Arc, Mutex};

use crate::game::game_item::GameItem;
use crate::game::game_projects::game_project::GameProject;
use crate::user::user::User;

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum PlayerRole {
    Player, // 玩家
    Dealer, // 荷官
}

/// 玩家
#[derive(Debug)]
pub struct Player {
    target_game: GameProject,
    player_role: PlayerRole,
    user: Arc<User>,
    game_item: Arc<Mutex<Vec<Arc<dyn GameItem>>>>,
    token: Arc<Mutex<u16>>, // 质押筹码数量
}

impl Player {
    pub fn new(
        target_game: GameProject,
        player_role: PlayerRole,
        user: Arc<User>,
        game_item: Arc<Mutex<Vec<Arc<dyn GameItem>>>>,
        token: u16,
    ) -> Self {
        Player {
            target_game,
            player_role,
            user,
            game_item,
            token: Arc::new(Mutex::new(token)),
        }
    }

    pub fn new_with_token(
        target_game: GameProject,
        player_role: PlayerRole,
        user: Arc<User>,
        game_item: Arc<Mutex<Vec<Arc<dyn GameItem>>>>,
        token: Arc<Mutex<u16>>,
    ) -> Self {
        Player {
            target_game,
            player_role,
            user,
            game_item,
            token,
        }
    }

    pub fn update_player_role(&mut self, new_role: PlayerRole) {
        self.player_role = new_role;
    }

    pub fn update_game_item(&mut self, new_game_item: Arc<Mutex<Vec<Arc<dyn GameItem>>>>) {
        self.game_item = new_game_item;
    }

    pub fn user(&self) -> &Arc<User> {
        &self.user
    }

    pub fn role(&self) -> PlayerRole {
        self.player_role
    }

    pub fn target_game(&self) -> GameProject {
        self.target_game
    }

    pub fn token(&self) -> u16 {
        *self.token.lock().unwrap()
    }

    pub fn token_ref(&self) -> Arc<Mutex<u16>> {
        self.token.clone()
    }

    pub fn set_token(&self, value: u16) {
        *self.token.lock().unwrap() = value;
    }
}

// 按 User 的 Arc 指针判同一玩家
impl Hash for Player {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.user).hash(state);
    }
}

impl PartialEq for Player {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.user, &other.user)
    }
}

impl Eq for Player {}
