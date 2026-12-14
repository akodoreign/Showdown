use super::SetPieces;
use rokugan_sim::matchsim::{EmitPayload, MatchHooks};

/// Tee only the sim's emitted events; preserve every existing call and return
/// value (notably voice duration, which affects sim intro timing).
pub(crate) struct ObserveHooks<'a, H> {
    pub(crate) dragon_hits: Option<Vec<(String, rokugan_render::dragon::DragonArt)>>,
    pub(super) downstream: &'a mut H,
    pub(super) active: Option<&'a mut SetPieces>,
}

impl<'a, H> ObserveHooks<'a, H> {
    pub(crate) fn new(downstream: &'a mut H, active: Option<&'a mut SetPieces>) -> Self {
        Self { downstream, active, dragon_hits: None }
    }
}

impl<H: MatchHooks> MatchHooks for ObserveHooks<'_, H> {
    fn emit(&mut self, payload: EmitPayload) {
        if let Some(bus) = self.active.as_mut() {
            bus.observe(&payload);
        }
        if let Some(hits)=self.dragon_hits.as_mut()
            && let EmitPayload::Hit {attacker,move_name:Some(name),..}=&payload
            && let Some(art)=rokugan_render::dragon::DragonArt::for_move(name) {
            hits.push((attacker.clone(),art));
        }
        self.downstream.emit(payload);
    }

    fn voice(
        &mut self,
        id: &str,
        line: &str,
        side: i32,
        chance: f64,
        index: Option<f64>,
    ) -> Option<f64> {
        self.downstream.voice(id, line, side, chance, index)
    }

    fn sfx(&mut self, name: &str) {
        self.downstream.sfx(name);
    }

    fn stamp(&mut self, big: &str, small: &str) {
        self.downstream.stamp(big, small);
    }

    fn victory_off(&mut self) {
        self.downstream.victory_off();
    }

    fn popup(&mut self, side: i32, text: &str, color: u32) {
        self.downstream.popup(side, text, color);
    }

    fn combo_end(&mut self, side: i32) {
        self.downstream.combo_end(side);
    }

    fn announce(&mut self, text: &str, kind: &str) {
        self.downstream.announce(text, kind);
    }

    fn flash(&mut self, amount: f64) {
        self.downstream.flash(amount);
    }

    fn duck(&mut self, level: f64, sec: f64) {
        self.downstream.duck(level, sec);
    }

    fn cut_in(&mut self, fighter_id: &str, move_name: &str) {
        self.downstream.cut_in(fighter_id, move_name);
    }

    fn victory(&mut self, fighter_id: &str, quote: Option<&str>, perfect: bool) {
        self.downstream.victory(fighter_id, quote, perfect);
    }

    fn wipe(&mut self) {
        self.downstream.wipe();
    }
}
