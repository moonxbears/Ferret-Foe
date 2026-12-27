//! Pure-Rust chaos score, combo multiplier, landmark discovery, hoard den, and quest tracker (Godot-free).

use crate::game::save::ChaosSaveData;
use crate::world::landmarks::{LANDMARKS, LandmarkId};
use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct StuntEntry {
    pub seq: u64,
    pub label: String,
    pub points: u32,
    pub timer: f32,
}

#[derive(Debug, Clone)]
pub struct ToastMessage {
    pub title: String,
    pub subtitle: String,
    pub timer: f32,
    pub is_celebration: bool,
}

const MAX_PENDING_MP_STUNTS: usize = 32;

#[derive(Debug, Clone)]
pub struct ChaosManager {
    pub total_score: u64,
    pub combo_points: u64,
    pub combo_mult: f32,
    pub combo_timer: f32,
    pub discovered: [bool; LandmarkId::COUNT],
    pub hoard_counts: [u32; LandmarkId::COUNT],
    pub quest_progress: [u32; LandmarkId::COUNT],
    pub quest_completed: [bool; LandmarkId::COUNT],
    pub total_hoarded: u32,
    pub total_ragdolls: u32,
    pub stunt_feed: VecDeque<StuntEntry>,
    next_stunt_seq: u64,
    pub toast: Option<ToastMessage>,
    pub current_landmark: Option<LandmarkId>,
    pending_mp_stunts: Vec<(u32, String)>,
}

impl Default for ChaosManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ChaosManager {
    pub fn new() -> Self {
        Self {
            total_score: 0,
            combo_points: 0,
            combo_mult: 1.0,
            combo_timer: 0.0,
            discovered: [false; LandmarkId::COUNT],
            hoard_counts: [0; LandmarkId::COUNT],
            quest_progress: [0; LandmarkId::COUNT],
            quest_completed: [false; LandmarkId::COUNT],
            total_hoarded: 0,
            total_ragdolls: 0,
            stunt_feed: VecDeque::with_capacity(6),
            next_stunt_seq: 1,
            toast: None,
            current_landmark: None,
            pending_mp_stunts: Vec::with_capacity(MAX_PENDING_MP_STUNTS),
        }
    }

    pub fn update(&mut self, dt: f32) {
        if self.combo_timer > 0.0 {
            self.combo_timer -= dt;
            if self.combo_timer <= 0.0 {
                self.bank_combo();
            }
        }
        for entry in &mut self.stunt_feed {
            entry.timer -= dt;
        }
        while self.stunt_feed.front().map(|e| e.timer <= 0.0).unwrap_or(false) {
            self.stunt_feed.pop_front();
        }
        if let Some(t) = &mut self.toast {
            t.timer -= dt;
            if t.timer <= 0.0 {
                self.toast = None;
            }
        }
    }

    fn push_mp_stunt(&mut self, points: u32, label: &str) {
        if points == 0 {
            return;
        }
        if self.pending_mp_stunts.len() < MAX_PENDING_MP_STUNTS {
            self.pending_mp_stunts.push((points, label.to_string()));
        } else if let Some((last_pts, last_label)) = self.pending_mp_stunts.last_mut() {
            *last_pts = last_pts.saturating_add(points);
            last_label.clear();
            last_label.push_str(label);
        }
    }

    fn push_stunt_feed(&mut self, label: &str, points: u32) {
        let seq = self.next_stunt_seq;
        self.next_stunt_seq = self.next_stunt_seq.wrapping_add(1).max(1);
        self.stunt_feed.push_back(StuntEntry {
            seq,
            label: label.to_string(),
            points,
            timer: 3.4,
        });
        while self.stunt_feed.len() > 5 {
            self.stunt_feed.pop_front();
        }
    }

    /// Drains local chaos events queued for multiplayer broadcast.
    pub fn drain_mp_stunts(&mut self) -> std::vec::Drain<'_, (u32, String)> {
        self.pending_mp_stunts.drain(..)
    }

    /// Clears any queued outbound multiplayer chaos events (e.g., on disconnect, load, or reset).
    pub fn clear_mp_stunts(&mut self) {
        self.pending_mp_stunts.clear();
    }

    pub fn bank_combo(&mut self) {
        if self.combo_points > 0 {
            let earned = (self.combo_points as f32 * self.combo_mult).round() as u64;
            self.total_score += earned;
            self.combo_points = 0;
            self.combo_mult = 1.0;
            self.combo_timer = 0.0;
            let broadcast_pts = earned.min(u32::MAX as u64) as u32;
            self.push_mp_stunt(broadcast_pts, "COMBO BANK");
        }
    }

    pub fn award_stunt(&mut self, label: &str, base_points: u32, landmark: Option<LandmarkId>) {
        self.combo_points += base_points as u64;
        self.combo_mult = (self.combo_mult + 0.15).min(8.0);
        self.combo_timer = 4.5;
        // Immediate score feedback as well as banked multiplier bonus
        self.total_score += base_points as u64;
        self.push_stunt_feed(label, base_points);
        self.push_mp_stunt(base_points, label);

        if let Some(id) = landmark {
            self.advance_quest(id, 1);
        }
    }

    /// Applies a chaos stunt received from a remote multiplayer peer without feeding local combo
    /// multipliers, quest progression, or the outbound multiplayer broadcast queue.
    pub fn award_remote_stunt(&mut self, label: &str, points: u32) {
        self.total_score += u64::from(points);
        self.push_stunt_feed(label, points);
    }

    pub fn award_ragdoll(&mut self, label: &str, points: u32, landmark: Option<LandmarkId>) {
        self.total_ragdolls += 1;
        self.award_stunt(label, points, landmark);
    }

    pub fn visit_landmark(&mut self, id: LandmarkId) -> bool {
        self.current_landmark = Some(id);
        let idx = id as usize;
        if !self.discovered[idx] {
            self.discovered[idx] = true;
            let spec = &LANDMARKS[idx];
            self.award_stunt(&format!("DISCOVERED: {}", spec.short_name), 250, None);
            self.toast = Some(ToastMessage {
                title: format!("HERO CHAOS ZONE: {}", spec.name),
                subtitle: spec.gag_label.to_string(),
                timer: 4.5,
                is_celebration: true,
            });
            return true;
        }
        false
    }

    pub fn record_hoard(&mut self, id: LandmarkId, item_label: &str) -> bool {
        let idx = id as usize;
        let first_in_den = self.hoard_counts[idx] == 0;
        self.hoard_counts[idx] += 1;
        self.total_hoarded += 1;
        let spec = &LANDMARKS[idx];
        let bonus = if first_in_den { 500 } else { 200 };
        self.award_stunt(&format!("HOARDED {item_label}!"), bonus, Some(id));
        self.toast = Some(ToastMessage {
            title: if first_in_den {
                format!("SECRET HOARD DEN UNLOCKED!")
            } else {
                format!("STASHED IN {} DEN!", spec.short_name.to_uppercase())
            },
            subtitle: format!(
                "{item_label} safely tucked away ({}/{} dens filled)",
                self.dens_filled_count(),
                LandmarkId::COUNT,
            ),
            timer: 3.8,
            is_celebration: true,
        });
        first_in_den
    }

    /// Awards chaos points, pushes a stunt entry, and displays a celebratory milestone toast.
    pub fn award_activity_milestone(
        &mut self,
        title: String,
        subtitle: String,
        stunt_label: &str,
        bonus_points: u32,
    ) {
        self.award_stunt(stunt_label, bonus_points, None);
        self.toast = Some(ToastMessage {
            title,
            subtitle,
            timer: 4.2,
            is_celebration: true,
        });
    }

    pub fn advance_quest(&mut self, id: LandmarkId, amount: u32) {
        let idx = id as usize;
        if self.quest_completed[idx] {
            return;
        }
        let spec = &LANDMARKS[idx];
        self.quest_progress[idx] = (self.quest_progress[idx] + amount).min(spec.quest_target);
        if self.quest_progress[idx] >= spec.quest_target {
            self.quest_completed[idx] = true;
            self.total_score += 750;
            self.push_mp_stunt(750, "QUEST COMPLETE");
            self.toast = Some(ToastMessage {
                title: format!("QUEST COMPLETE: {}!", spec.quest_title),
                subtitle: format!("+750 Chaos at {}", spec.short_name),
                timer: 4.2,
                is_celebration: true,
            });
        }
    }

    /// Resets all score, discovery, hoard, quest, combo, and toast state for a new game.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Snapshots persistent chaos progression fields for multi-slot saving.
    pub fn to_save_data(&self) -> ChaosSaveData {
        ChaosSaveData {
            total_score: self.total_score,
            total_hoarded: self.total_hoarded,
            total_ragdolls: self.total_ragdolls,
            discovered: self.discovered,
            hoard_counts: self.hoard_counts,
            quest_progress: self.quest_progress,
            quest_completed: self.quest_completed,
        }
    }

    /// Restores persistent chaos progression fields from a save snapshot and clears live combos/toasts.
    pub fn apply_save_data(&mut self, data: &ChaosSaveData) {
        *self = Self::new();
        self.total_score = data.total_score;
        self.total_hoarded = data.total_hoarded;
        self.total_ragdolls = data.total_ragdolls;
        self.discovered = data.discovered;
        self.hoard_counts = data.hoard_counts;
        self.quest_progress = data.quest_progress;
        self.quest_completed = data.quest_completed;
    }

    pub fn discovered_count(&self) -> usize {
        self.discovered.iter().filter(|&&d| d).count()
    }

    pub fn dens_filled_count(&self) -> usize {
        self.hoard_counts.iter().filter(|&&c| c > 0).count()
    }

    pub fn quests_completed_count(&self) -> usize {
        self.quest_completed.iter().filter(|&&q| q).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaos_manager_tracks_discovery_hoards_and_quests() {
        let mut mgr = ChaosManager::new();
        assert!(mgr.visit_landmark(LandmarkId::CityArtMuseum));
        assert!(!mgr.visit_landmark(LandmarkId::CityArtMuseum));
        assert_eq!(mgr.discovered_count(), 1);
        assert!(mgr.total_score >= 250);

        assert!(mgr.record_hoard(LandmarkId::CityArtMuseum, "MARBLE BUST"));
        assert!(!mgr.record_hoard(LandmarkId::CityArtMuseum, "COFFEE CUP"));
        assert_eq!(mgr.dens_filled_count(), 1);
        assert_eq!(mgr.total_hoarded, 2);

        mgr.advance_quest(LandmarkId::CityArtMuseum, 10);
        assert!(mgr.quest_completed[LandmarkId::CityArtMuseum as usize]);
        assert_eq!(mgr.quests_completed_count(), 1);

        mgr.bank_combo();
        assert_eq!(mgr.combo_points, 0);
        assert!(mgr.total_score > 1600);

        let before = mgr.total_score;
        mgr.award_activity_milestone(
            "GOLDEN TROPHY!".to_owned(),
            "Found Lookout Ridge Crest".to_owned(),
            "TROPHY: Lookout Ridge Crest",
            400,
        );
        assert_eq!(mgr.total_score, before + 400);
        assert_eq!(
            mgr.toast.as_ref().map(|t| t.title.as_str()),
            Some("GOLDEN TROPHY!")
        );
    }

    #[test]
    fn remote_stunt_skips_combo_and_outbound_mp_queue() {
        let mut mgr = ChaosManager::new();
        mgr.award_remote_stunt("PEER DOOK", 250);
        assert_eq!(mgr.total_score, 250);
        assert_eq!(mgr.combo_points, 0);
        assert_eq!(mgr.combo_mult, 1.0);
        assert_eq!(mgr.combo_timer, 0.0);
        assert_eq!(mgr.stunt_feed.len(), 1);
        assert!(mgr.drain_mp_stunts().collect::<Vec<_>>().is_empty());

        mgr.update(10.0);
        assert_eq!(mgr.total_score, 250);
        assert!(mgr.drain_mp_stunts().collect::<Vec<_>>().is_empty());

        // Local stunt, combo bank, and quest completion emit exact outbound MP labels.
        mgr.award_stunt("LOCAL FLIP", 100, Some(LandmarkId::CityArtMuseum));
        mgr.advance_quest(LandmarkId::CityArtMuseum, 10);
        mgr.bank_combo();
        let events: Vec<(u32, String)> = mgr.drain_mp_stunts().collect();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0], (100, "LOCAL FLIP".to_owned()));
        assert_eq!(events[1], (750, "QUEST COMPLETE".to_owned()));
        assert_eq!(events[2].1, "COMBO BANK");
        assert!(events[2].0 >= 100);
        assert!(mgr.drain_mp_stunts().collect::<Vec<_>>().is_empty());
    }
}
