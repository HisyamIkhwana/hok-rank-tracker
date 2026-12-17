use chrono::Local;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};

pub type SharedState = Arc<RwLock<AppState>>;

const TOTAL_BEFORE_KING: i64 = 104;

/// Peak Tournament (Turnamen Puncak) points start here each season.
pub const PEAK_START_POINTS: i64 = 1200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LadderTier {
    Bronze,
    Silver,
    Gold,
    Platinum,
    Diamond,
    Master,
}

impl LadderTier {
    pub const ALL: [LadderTier; 6] = [
        LadderTier::Bronze,
        LadderTier::Silver,
        LadderTier::Gold,
        LadderTier::Platinum,
        LadderTier::Diamond,
        LadderTier::Master,
    ];

    pub fn name(self) -> &'static str {
        match self {
            LadderTier::Bronze => "Bronze",
            LadderTier::Silver => "Silver",
            LadderTier::Gold => "Gold",
            LadderTier::Platinum => "Platinum",
            LadderTier::Diamond => "Diamond",
            LadderTier::Master => "Master",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            LadderTier::Bronze => "bronze",
            LadderTier::Silver => "silver",
            LadderTier::Gold => "gold",
            LadderTier::Platinum => "platinum",
            LadderTier::Diamond => "diamond",
            LadderTier::Master => "master",
        }
    }

    pub fn divisions(self) -> u8 {
        match self {
            LadderTier::Bronze | LadderTier::Silver => 3,
            LadderTier::Gold | LadderTier::Platinum => 4,
            LadderTier::Diamond | LadderTier::Master => 5,
        }
    }

    pub fn stars_per_division(self) -> u8 {
        match self {
            LadderTier::Bronze | LadderTier::Silver => 3,
            LadderTier::Gold => 4,
            LadderTier::Platinum | LadderTier::Diamond | LadderTier::Master => 5,
        }
    }

    pub fn next(self) -> Option<Self> {
        match self {
            LadderTier::Bronze => Some(LadderTier::Silver),
            LadderTier::Silver => Some(LadderTier::Gold),
            LadderTier::Gold => Some(LadderTier::Platinum),
            LadderTier::Platinum => Some(LadderTier::Diamond),
            LadderTier::Diamond => Some(LadderTier::Master),
            LadderTier::Master => None,
        }
    }

    pub fn prev(self) -> Option<Self> {
        match self {
            LadderTier::Bronze => None,
            LadderTier::Silver => Some(LadderTier::Bronze),
            LadderTier::Gold => Some(LadderTier::Silver),
            LadderTier::Platinum => Some(LadderTier::Gold),
            LadderTier::Diamond => Some(LadderTier::Platinum),
            LadderTier::Master => Some(LadderTier::Diamond),
        }
    }

    pub fn total_stars(self) -> i64 {
        match self {
            LadderTier::Bronze => 9,
            LadderTier::Silver => 9,
            LadderTier::Gold => 16,
            LadderTier::Platinum => 20,
            LadderTier::Diamond => 25,
            LadderTier::Master => 25,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub win: bool,
    pub delta: i32,
    pub label: String,
    pub time: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppState {
    pub wins: u32,
    pub losses: u32,
    pub in_king: bool,
    pub tier: LadderTier,
    pub division_index: u8,
    pub stars_in_division: u8,
    pub king_stars: i64,
    pub history: Vec<HistoryEntry>,
    /// Peak Tournament (Turnamen Puncak) points, tracked independently of the
    /// main rank ladder. Defaults to 1200 when the field is absent in old state.
    #[serde(default = "default_peak_points")]
    pub peak_points: i64,
    #[serde(default)]
    pub peak_history: Vec<HistoryEntry>,
    /// Which tracker is currently active: "ranked" or "peak". The overlay and
    /// the control panel both follow this selection.
    #[serde(default = "default_mode")]
    pub mode: String,
}

fn default_peak_points() -> i64 {
    PEAK_START_POINTS
}

fn default_mode() -> String {
    "ranked".to_string()
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            wins: 0,
            losses: 0,
            in_king: false,
            tier: LadderTier::Bronze,
            division_index: 0,
            stars_in_division: 0,
            king_stars: 0,
            history: Vec::new(),
            peak_points: PEAK_START_POINTS,
            peak_history: Vec::new(),
            mode: default_mode(),
        }
    }
}

impl AppState {
    fn current_cap(&self) -> u8 {
        self.tier.stars_per_division()
    }

    pub fn division_label(&self) -> String {
        let n = self.tier.divisions();
        roman(n.saturating_sub(self.division_index))
    }

    pub fn rank_label(&self) -> String {
        if self.in_king {
            self.king_tier().name().to_string()
        } else {
            format!("{} {}", self.tier.name(), self.division_label())
        }
    }

    pub fn rank_slug(&self) -> String {
        if self.in_king {
            self.king_tier().slug().to_string()
        } else {
            self.tier.slug().to_string()
        }
    }

    pub fn king_tier(&self) -> KingTier {
        if !self.in_king {
            return KingTier::from_stars(0);
        }
        KingTier::from_stars(self.king_stars)
    }

    pub fn stars_display(&self) -> String {
        if self.in_king {
            format!("{}", self.king_stars)
        } else {
            format!("{} / {}", self.stars_in_division, self.current_cap())
        }
    }

    pub fn total_stars(&self) -> i64 {
        if self.in_king {
            TOTAL_BEFORE_KING + self.king_stars
        } else {
            let mut total = 0;
            for tier in LadderTier::ALL {
                if tier == self.tier {
                    break;
                }
                total += tier.total_stars();
            }
            total + self.division_index as i64 * self.current_cap() as i64
                + self.stars_in_division as i64
        }
    }

    pub fn win_rate(&self) -> f64 {
        let total = self.wins + self.losses;
        if total == 0 {
            0.0
        } else {
            self.wins as f64 / total as f64 * 100.0
        }
    }

    pub fn apply(&mut self, win: bool, delta: i32) {
        if win {
            self.wins += 1;
        } else {
            self.losses += 1;
        }

        if delta > 0 {
            self.gain(delta);
        } else if delta < 0 {
            self.lose(-delta);
        }

        let label = if win {
            format!("Menang +{}", delta)
        } else if delta == 0 {
            "Kalah 0 (proteksi)".to_string()
        } else {
            format!("Kalah -{}", -delta)
        };
        self.history.insert(
            0,
            HistoryEntry {
                win,
                delta,
                label,
                time: Local::now().format("%H:%M").to_string(),
            },
        );
        if self.history.len() > 20 {
            self.history.truncate(20);
        }
    }

    /// Reset only the ranked-match statistics. Peak Points are a separate
    /// tracker and keep their value (use `reset_peak_history` for its log).
    pub fn reset_stats(&mut self) {
        self.wins = 0;
        self.losses = 0;
        self.history.clear();
    }

    /// Add a signed amount of Peak Points (never goes below zero) and log it.
    pub fn apply_peak(&mut self, delta: i32) {
        self.peak_points = (self.peak_points + delta as i64).max(0);
        let label = if delta >= 0 {
            format!("Peak +{}", delta)
        } else {
            format!("Peak {}", delta)
        };
        self.peak_history.insert(
            0,
            HistoryEntry {
                win: delta >= 0,
                delta,
                label,
                time: Local::now().format("%H:%M").to_string(),
            },
        );
        if self.peak_history.len() > 20 {
            self.peak_history.truncate(20);
        }
    }

    /// Set the Peak Points total directly (the "poin awal" field), recording
    /// the change in history so it is visible in the log.
    pub fn set_peak_points(&mut self, points: i64) {
        let points = points.max(0);
        let delta = points - self.peak_points;
        self.peak_points = points;
        let label = if delta == 0 {
            format!("Poin awal {}", points)
        } else if delta > 0 {
            format!("Poin awal {} (+{})", points, delta)
        } else {
            format!("Poin awal {} ({})", points, delta)
        };
        self.peak_history.insert(
            0,
            HistoryEntry {
                win: delta >= 0,
                delta: delta as i32,
                label,
                time: Local::now().format("%H:%M").to_string(),
            },
        );
        if self.peak_history.len() > 20 {
            self.peak_history.truncate(20);
        }
    }

    /// Clear only the Peak history log; the current points value is untouched.
    pub fn reset_peak_history(&mut self) {
        self.peak_history.clear();
    }

    pub fn set_mode(&mut self, mode: &str) {
        self.mode = match mode {
            "peak" => "peak".to_string(),
            _ => "ranked".to_string(),
        };
    }

    fn gain(&mut self, mut amount: i32) {
        while amount > 0 {
            if self.in_king {
                self.king_stars += 1;
                amount -= 1;
                continue;
            }
            let cap = self.current_cap();
            if self.stars_in_division + 1 < cap {
                self.stars_in_division += 1;
                amount -= 1;
            } else if self.division_index + 1 < self.tier.divisions() {
                self.division_index += 1;
                self.stars_in_division = 0;
                amount -= 1;
            } else if let Some(next) = self.tier.next() {
                self.tier = next;
                self.division_index = 0;
                self.stars_in_division = 0;
                amount -= 1;
            } else {
                self.in_king = true;
                self.king_stars = 0;
                return;
            }
        }
    }

    fn lose(&mut self, mut amount: i32) {
        while amount > 0 {
            if self.in_king {
                if self.king_stars > 0 {
                    self.king_stars -= 1;
                }
                amount -= 1;
                continue;
            }
            if self.stars_in_division > 0 {
                self.stars_in_division -= 1;
                amount -= 1;
            } else if self.division_index > 0 {
                self.division_index -= 1;
                self.stars_in_division = self.current_cap().saturating_sub(1);
                amount -= 1;
            } else if let Some(prev) = self.tier.prev() {
                self.tier = prev;
                self.division_index = prev.divisions() - 1;
                self.stars_in_division = prev.stars_per_division() - 1;
                amount -= 1;
            } else {
                return;
            }
        }
    }

    pub fn set_ladder(&mut self, tier: LadderTier, division_index: u8, stars: u8) {
        self.in_king = false;
        self.tier = tier;
        self.division_index = division_index.min(tier.divisions() - 1);
        self.stars_in_division = stars.min(tier.stars_per_division());
    }

    pub fn set_king(&mut self, stars: i64) {
        self.in_king = true;
        self.king_stars = stars.max(0);
    }

    pub fn public(&self) -> PublicState {
        PublicState {
            rank: self.rank_label(),
            rank_slug: self.rank_slug(),
            stars: if self.in_king { self.king_stars } else { self.stars_in_division as i64 },
            stars_text: self.stars_display(),
            total_stars: self.total_stars(),
            wins: self.wins,
            losses: self.losses,
            win_rate: self.win_rate(),
            in_king: self.in_king,
            history: self.history.iter().take(5).cloned().collect(),
            peak_points: self.peak_points,
            peak_label: peak_label(self.peak_points),
            peak_history: self.peak_history.iter().take(5).cloned().collect(),
            mode: self.mode.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KingTier {
    Grandmaster,
    Mythic,
    Epic,
    Legend,
}

impl KingTier {
    pub fn from_stars(stars: i64) -> Self {
        match stars {
            0..=24 => KingTier::Grandmaster,
            25..=49 => KingTier::Mythic,
            50..=99 => KingTier::Epic,
            _ => KingTier::Legend,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            KingTier::Grandmaster => "Grandmaster",
            KingTier::Mythic => "Mythic",
            KingTier::Epic => "Epic",
            KingTier::Legend => "Legend",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            KingTier::Grandmaster => "grandmaster",
            KingTier::Mythic => "mythic",
            KingTier::Epic => "epic",
            KingTier::Legend => "legend",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PublicState {
    pub rank: String,
    pub rank_slug: String,
    pub stars: i64,
    pub stars_text: String,
    pub total_stars: i64,
    pub wins: u32,
    pub losses: u32,
    pub win_rate: f64,
    pub in_king: bool,
    pub history: Vec<HistoryEntry>,
    pub peak_points: i64,
    pub peak_label: String,
    pub peak_history: Vec<HistoryEntry>,
    pub mode: String,
}

/// The milestone band a given Peak Points total falls into.
pub fn peak_label(points: i64) -> String {
    match points {
        ..=1299 => "Rookie".to_string(),
        1300..=1499 => "Glory Cast".to_string(),
        1500..=1799 => "Glory Cast+".to_string(),
        1800..=1899 => "Puncak Terbatas".to_string(),
        1900..=1999 => "Top 1000".to_string(),
        _ => "Top 100".to_string(),
    }
}

pub fn state_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("state.json")))
        .unwrap_or_else(|| PathBuf::from("state.json"))
}

pub fn load_state() -> AppState {
    let path = state_path();
    match fs::read_to_string(path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => AppState::default(),
    }
}

pub fn save_state(state: &AppState) {
    let path = state_path();
    if let Ok(content) = serde_json::to_string_pretty(state) {
        let _ = fs::write(path, content);
    }
}

fn roman(n: u8) -> String {
    match n {
        1 => "I".to_string(),
        2 => "II".to_string(),
        3 => "III".to_string(),
        4 => "IV".to_string(),
        5 => "V".to_string(),
        _ => n.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn king_thresholds() {
        for (stars, expected) in [
            (0, "Grandmaster"),
            (24, "Grandmaster"),
            (25, "Mythic"),
            (49, "Mythic"),
            (50, "Epic"),
            (99, "Epic"),
            (100, "Legend"),
            (250, "Legend"),
        ] {
            let mut state = AppState::default();
            state.set_king(stars);
            assert_eq!(state.rank_label(), expected, "stars={stars}");
            assert_eq!(state.total_stars(), 104 + stars);
        }
    }

    #[test]
    fn ladder_thresholds() {
        let mut state = AppState::default();
        assert_eq!(state.rank_label(), "Bronze III");
        state.apply(true, 9);
        assert_eq!(state.rank_label(), "Silver III");
        state.apply(true, 9 + 16 + 20 + 25 + 20);
        assert_eq!(state.rank_label(), "Master I");
        assert_eq!(state.stars_in_division, 0);
        state.apply(true, 5);
        assert!(state.in_king);
        assert_eq!(state.king_stars, 0);
        assert_eq!(state.total_stars(), 104);
    }

    #[test]
    fn manual_stars_allow_full_division_cap() {
        for tier in LadderTier::ALL {
            let mut state = AppState::default();
            let cap = tier.stars_per_division();
            state.set_ladder(tier, tier.divisions() - 1, cap);
            assert_eq!(state.stars_in_division, cap, "tier={}", tier.name());
            assert_eq!(state.stars_display(), format!("{cap} / {cap}"));
        }
    }

    #[test]
    fn reset_stats_keeps_rank_and_stars() {
        let mut state = AppState::default();
        state.set_king(37);
        state.apply(true, 2);
        state.apply(false, -1);
        state.reset_stats();
        assert_eq!(state.wins, 0);
        assert_eq!(state.losses, 0);
        assert!(state.history.is_empty());
        assert!(state.in_king);
        assert_eq!(state.king_stars, 38);
        assert_eq!(state.rank_label(), "Mythic");
    }

    #[test]
    fn reset_stats_keeps_peak_points_and_history() {
        let mut state = AppState::default();
        state.apply_peak(15);
        state.reset_stats();
        assert_eq!(state.peak_points, 1215);
        assert_eq!(state.peak_history.len(), 1);
    }

    #[test]
    fn reset_peak_history_keeps_points() {
        let mut state = AppState::default();
        state.apply_peak(15);
        state.reset_peak_history();
        assert_eq!(state.peak_points, 1215);
        assert!(state.peak_history.is_empty());
    }

    #[test]
    fn set_peak_points_is_logged_as_start_value() {
        let mut state = AppState::default();
        state.set_peak_points(1180);
        assert_eq!(state.peak_points, 1180);
        assert_eq!(state.peak_history.len(), 1);
        assert_eq!(state.peak_history[0].label, "Poin awal 1180 (-20)");
    }

    #[test]
    fn protected_loss_keeps_stars() {
        let mut state = AppState::default();
        state.apply(true, 2);
        state.apply(false, 0);
        assert_eq!(state.stars_in_division, 2);
        assert_eq!(state.wins, 1);
        assert_eq!(state.losses, 1);
    }

    #[test]
    fn peak_points_start_at_1200_and_clamp() {
        let mut state = AppState::default();
        assert_eq!(state.peak_points, 1200);
        state.apply_peak(25);
        assert_eq!(state.peak_points, 1225);
        state.apply_peak(-15);
        assert_eq!(state.peak_points, 1210);
        assert_eq!(state.peak_history.len(), 2);
        // Never drops below zero.
        state.apply_peak(-99999);
        assert_eq!(state.peak_points, 0);
        state.set_peak_points(1500);
        assert_eq!(state.peak_points, 1500);
    }

    #[test]
    fn peak_milestone_labels() {
        assert_eq!(peak_label(1200), "Rookie");
        assert_eq!(peak_label(1300), "Glory Cast");
        assert_eq!(peak_label(1500), "Glory Cast+");
        assert_eq!(peak_label(1800), "Puncak Terbatas");
        assert_eq!(peak_label(1900), "Top 1000");
        assert_eq!(peak_label(2000), "Top 100");
    }

    #[test]
    fn old_state_without_peak_field_defaults_to_1200() {
        let json = r#"{"wins":1,"losses":0,"in_king":true,"tier":"Master","division_index":0,"stars_in_division":0,"king_stars":45,"history":[]}"#;
        let state: AppState = serde_json::from_str(json).unwrap();
        assert_eq!(state.peak_points, 1200);
        assert!(state.peak_history.is_empty());
    }
}
