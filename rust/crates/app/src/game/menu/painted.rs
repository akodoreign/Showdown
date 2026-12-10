//! Screens using the painted menu theme. These render through GameApp, not
//! through rokugan-ui's fallback screen implementation.
use super::{menu_theme::*, *};
use egui::{Align2, Color32, Painter, Rect, pos2, vec2};
use rokugan_ui::{
    data::{ArenaTable, FighterRow},
    theme::{self, BOTH_HL, DIM, GOLD, INK, P1_HL, P2_HL},
};
use std::path::Path;

const TITLE_ROW_WIDTH: f32 = 320.;
const TITLE_ROW_HEIGHT: f32 = 36.; // 19px body with native 9px-class inset; 4px row gap
const TITLE_ROW_GAP: f32 = 4.;
const TITLE_ROW_TOP: f32 = 222.; // logo stack plus .menu's 18px breathing room
const TITLE_FOOT: f32 = 14.;
const CHAR_COLUMNS: usize = 5;
const CHAR_WRAP_WIDTH: f32 = 1280. * 0.98;
const CHAR_SIDE_GAP: f32 = 12.8;
const CHAR_GRID_WIDTH: f32 = 1280. * 0.42;
const CHAR_GRID_GAP: f32 = 7.68;
const CHAR_TILE_W: f32 =
    (CHAR_GRID_WIDTH - (CHAR_COLUMNS - 1) as f32 * CHAR_GRID_GAP) / CHAR_COLUMNS as f32;
const CHAR_TILE_H: f32 = CHAR_TILE_W * (136. / 108.);
const PANEL_X: f32 = (1280. - CHAR_WRAP_WIDTH) / 2.;
const PANEL_Y: f32 = 59.;
const PANEL_W: f32 = (CHAR_WRAP_WIDTH - CHAR_GRID_WIDTH - 2. * CHAR_SIDE_GAP) / 2.;
const PANEL_INSET: f32 = 12.;
const PANEL_MARK: f32 = 3.;
const PANEL_PORTRAIT_H: f32 = 300.;
const STAGE_COLUMNS: usize = 4;
const STAGE_W: f32 = 230.;
const STAGE_H: f32 = 190.;
const STAGE_GAP: f32 = 12.;
const STAGE_INSET: f32 = 6.;
const STAGE_IMAGE_H: f32 = 130.;

pub(super) fn title(
    ui: &egui::Ui,
    nav: MenuNav,
    cursor: &mut usize,
    entries: &[&str],
    unavailable: bool,
    root: &Path,
    art: &mut MenuArt,
) -> Option<usize> {
    let area = ui.max_rect();
    let c = Canvas::new(area);
    let p = ui.painter();
    art.plate(p, root, area, Plate::Title);
    for (id, x, mirror) in [("sayo", 86., false), ("rensei", 915., true)] {
        if let Some(tex) = art.get(p, root, Art::TitleBust(id)) {
            portrait(
                p,
                tex,
                c.rect(x, 333., 278., 320.),
                mirror,
                Color32::from_gray(211),
            );
        }
    }
    let kanji = c.rect(640., 79., 0., 0.).min;
    for [dx, dy] in [[-1., 0.], [1., 0.], [0., 1.], [0., -1.]] {
        c.label(
            p,
            kanji + vec2(dx, dy) * c.scale,
            Align2::CENTER_CENTER,
            "剣風録",
            Face::brush(92.).track(0.10),
            Color32::from_white_alpha(156),
        );
    }
    c.label(
        p,
        kanji,
        Align2::CENTER_CENTER,
        "剣風録",
        Face::brush(92.).track(0.10),
        theme::RED,
    );
    c.shadow(
        p,
        c.rect(640., 161., 0., 0.).min,
        Align2::CENTER_CENTER,
        "Rokugan Showdown",
        Face::brush(54.).track(0.12),
        INK,
        Color32::BLACK,
    );
    c.shadow(
        p,
        c.rect(640., 201., 0., 0.).min,
        Align2::CENTER_CENTER,
        "BLADES OF THE NINE ROADS",
        Face::body(14.).track(0.30),
        GOLD,
        Color32::BLACK,
    );
    c.label(
        p,
        pos2(area.center().x, area.bottom() - TITLE_FOOT * c.scale),
        Align2::CENTER_BOTTOM,
        "Unofficial Legend of the Five Rings fan game · Keyboard or Xbox / PlayStation controller",
        Face::body(12.),
        DIM,
    );
    if unavailable {
        c.hint(
            p,
            c.rect(640., 665., 0., 0.).min,
            "Arcade opponents unavailable",
            GOLD,
        );
    }

    *cursor = move_cursor(*cursor, entries.len(), 1, nav);
    let moved = ui.input(|i| {
        i.pointer.delta() != egui::Vec2::ZERO
            || i.events
                .iter()
                .any(|e| matches!(e, egui::Event::PointerMoved(_)))
    });
    let mut clicked = None;
    let mut rects = Vec::with_capacity(entries.len());
    for (i, name) in entries.iter().enumerate() {
        let rect = c.rect(
            640. - TITLE_ROW_WIDTH / 2.,
            TITLE_ROW_TOP + i as f32 * (TITLE_ROW_HEIGHT + TITLE_ROW_GAP),
            TITLE_ROW_WIDTH,
            TITLE_ROW_HEIGHT,
        );
        let response = control(
            ui,
            rect,
            ui.scope_id().with(("title-menu-row", i)),
            name,
            i == *cursor,
        );
        if activated(&response, nav) {
            *cursor = i;
            clicked = Some(i);
        } else if moved && response.hovered() {
            *cursor = i;
        }
        rects.push((rect, response.has_focus()));
    }
    for (i, (&name, (rect, focus))) in entries.iter().zip(rects).enumerate() {
        let selected = i == *cursor;
        row_gradient(p, rect, selected);
        if focus {
            c.rim(p, rect, 1., GOLD);
        }
        c.shadow(
            p,
            rect.center(),
            Align2::CENTER_CENTER,
            name,
            Face::body(19.),
            if selected { Color32::WHITE } else { INK },
            if selected { MENU_GLOW } else { Color32::BLACK },
        );
    }
    clicked.or_else(|| nav.confirm.then_some(*cursor))
}

impl GameApp {
    pub(super) fn choose_fighter(&mut self, ui: &egui::Ui, nav: MenuNav, mode: Mode) {
        let side = self.menus.side;
        let ids: Vec<_> = rokugan_sim::data::ROSTER
            .iter()
            .map(|def| def.id)
            .filter(|id| rokugan_story::roster::is_playable(id))
            .collect();
        let initial_p2 = ids.iter().position(|&id| id == "haruki").unwrap_or(0);
        if nav.back {
            if side == 1 {
                self.menus.opponent_cursor = Some(self.menus.cursor);
                self.menus.cursor = ids
                    .iter()
                    .position(|&id| id == self.menus.fighters[0])
                    .unwrap_or(0);
                self.menus.side = 0;
            } else {
                self.apply_ui_action(FrameAction::Navigate(Screen::Title));
            }
            return;
        }
        let area = ui.max_rect();
        let c = Canvas::new(area);
        let p = ui.painter();
        let roster = self.ui.roster();
        let art = &mut self.menus.painted;
        art.plate(p, &self.root, area, Plate::Characters);
        c.heading(
            p,
            match mode {
                Mode::Arcade => "Arcade — choose your traveler",
                Mode::Versus => "Versus — choose your fighters",
                Mode::VersusCpu => "Versus CPU — you, then your opponent",
                Mode::Training => "Training Dojo — you, then your partner",
            },
        );
        self.menus.cursor = move_cursor(self.menus.cursor, ids.len(), CHAR_COLUMNS, nav);
        let grid_left = 640. - CHAR_GRID_WIDTH / 2.;
        let grid_top = (PANEL_Y + 711.) / 2.
            - (ids.len().div_ceil(CHAR_COLUMNS) as f32 * (CHAR_TILE_H + CHAR_GRID_GAP)
                - CHAR_GRID_GAP)
                / 2.;
        let mut chosen = nav.confirm;
        let mut cells = Vec::with_capacity(ids.len());
        for (i, id) in ids.iter().enumerate() {
            let rect = c.rect(
                grid_left + (i % CHAR_COLUMNS) as f32 * (CHAR_TILE_W + CHAR_GRID_GAP),
                grid_top + (i / CHAR_COLUMNS) as f32 * (CHAR_TILE_H + CHAR_GRID_GAP),
                CHAR_TILE_W,
                CHAR_TILE_H,
            );
            let info = roster
                .get(id)
                .expect("UI data covers the simulation roster");
            let response = control(
                ui,
                rect,
                ui.scope_id().with(("fighter-cell", i)),
                &info.name,
                i == self.menus.cursor,
            );
            if activated(&response, nav) {
                // Stock select clicks move first, then lock on the selected cell.
                chosen =
                    i == self.menus.cursor || !response.clicked_by(egui::PointerButton::Primary);
                self.menus.cursor = i;
            }
            cells.push((rect, info, response.has_focus()));
        }
        let active = ids[self.menus.cursor];
        let p1 = if side == 0 {
            active
        } else {
            &self.menus.fighters[0]
        };
        let p2 = (mode != Mode::Arcade).then(|| {
            if side == 1 {
                active
            } else {
                ids[self.menus.opponent_cursor.unwrap_or(initial_p2)]
            }
        });
        for (rect, info, focused) in cells {
            let rim = match (info.id == p1, Some(info.id.as_str()) == p2) {
                (true, true) => BOTH_HL,
                (true, false) => P1_HL,
                (false, true) => P2_HL,
                _ if focused => GOLD,
                _ => CELL_RIM,
            };
            if rim != CELL_RIM {
                c.glow(p, rect, rim);
            }
            tile_lacquer(p, rect, theme::hex_rgb(info.color));
            let inside = rect.shrink(2. * c.scale);
            let tile = p.with_clip_rect(inside);
            if let Some(tex) = art.get(p, &self.root, Art::Bust(&info.id)) {
                let size = tex.resolution_vec2();
                let h = inside.width() * size.y / size.x;
                portrait(
                    &tile,
                    tex,
                    Rect::from_min_size(
                        inside.min - vec2(0., 6. * c.scale),
                        vec2(inside.width(), h),
                    ),
                    false,
                    Color32::WHITE,
                );
            } else {
                c.label(
                    &tile,
                    inside.center(),
                    Align2::CENTER_CENTER,
                    info.mon,
                    Face::brush(42.),
                    INK,
                );
            }
            let label = Rect::from_min_max(
                pos2(inside.left(), inside.bottom() - 19. * c.scale),
                inside.max,
            );
            tile.rect_filled(label, 0, TILE_LABEL);
            let short = info
                .name
                .split_whitespace()
                .next_back()
                .unwrap_or(&info.name);
            c.label(
                &tile,
                label.center(),
                Align2::CENTER_CENTER,
                short,
                Face::body(12.),
                INK,
            );
            c.rim(p, rect, 2., rim);
        }
        let looks = self
            .menus
            .wardrobe
            .picks(&[p1.into(), p2.unwrap_or_default().into()]);
        for (slot, id) in [Some(p1), p2].into_iter().enumerate() {
            let x = if slot == 0 {
                PANEL_X
            } else {
                1280. - PANEL_X - PANEL_W
            };
            let rect = c.rect(x, PANEL_Y, PANEL_W, if id.is_some() { 652. } else { 328. });
            let stripe = if slot == 0 { P1_HL } else { P2_HL };
            p.rect_filled(rect, 0, theme::PANEL);
            p.rect_filled(c.rect(x, PANEL_Y, PANEL_W, PANEL_MARK), 0, stripe);
            let Some(id) = id else {
                c.label(
                    p,
                    c.rect(x + PANEL_W / 2., 255., 0., 0.).min,
                    Align2::CENTER_CENTER,
                    "CPU",
                    Face::brush(40.),
                    DIM,
                );
                for (i, text) in ["Opponents follow the", "arcade road"].iter().enumerate() {
                    c.label(
                        p,
                        c.rect(x + PANEL_W / 2., 304. + i as f32 * 42., 0., 0.).min,
                        Align2::CENTER_CENTER,
                        text,
                        Face::brush(30.),
                        DIM,
                    );
                }
                continue;
            };
            let info = roster.get(id).expect("UI data covers selected fighter");
            let look = if mode != Mode::Arcade && self.ui.outfits().version == 1 {
                looks[slot]
                    .as_deref()
                    .and_then(|key| {
                        self.ui
                            .outfits()
                            .outfits_for(id)
                            .iter()
                            .find(|r| r.id == key)
                    })
                    .map_or("Stock", |row| row.name.as_str())
            } else {
                "Stock"
            };
            let locked = slot < side;
            let portrait = art.get(p, &self.root, Art::Bust(id));
            fighter_panel(
                &c,
                &p.with_clip_rect(rect),
                x,
                info,
                portrait,
                look,
                slot,
                locked,
            );
        }
        let hint = if mode == Mode::Arcade {
            "Move: stick / arrows   ·   Confirm: choose traveler   ·   Back"
        } else if side == 0 {
            "Move: stick / arrows   ·   Confirm: lock P1   ·   Back"
        } else {
            "Move: stick / arrows   ·   Confirm: lock P2   ·   Back: unlock P1"
        };
        c.hint(p, c.rect(640., 687., 0., 0.).min, hint, SELECT_HINT);
        if chosen {
            if mode == Mode::Arcade {
                self.choose_road(active);
                return;
            }
            self.menus.fighters[side] = active.into();
            if side == 0 {
                self.menus.side = 1;
                self.menus.cursor = self.menus.opponent_cursor.unwrap_or(initial_p2);
            } else {
                self.apply_ui_action(FrameAction::Navigate(Screen::Stages(mode)));
            }
        }
    }

    pub(super) fn choose_stage(&mut self, ui: &egui::Ui, nav: MenuNav, mode: Mode) {
        if nav.back {
            self.apply_ui_action(FrameAction::Navigate(Screen::Characters(mode)));
            return;
        }
        let stages: Vec<_> = selectable_stages(&self.save.story).collect();
        let area = ui.max_rect();
        let c = Canvas::new(area);
        let p = ui.painter();
        let art = &mut self.menus.painted;
        art.plate(p, &self.root, area, Plate::Stages);
        c.heading(p, "Choose the Arena");
        self.menus.cursor = move_cursor(self.menus.cursor, stages.len() + 1, STAGE_COLUMNS, nav);
        let first = (1280.
            - (STAGE_W * STAGE_COLUMNS as f32 + STAGE_GAP * (STAGE_COLUMNS - 1) as f32))
            / 2.;
        let mut clicked = None;
        let tiles: Vec<_> = std::iter::once(None)
            .chain(stages.iter().copied().map(Some))
            .enumerate()
            .map(|(i, stage)| {
                let x = first + (i % STAGE_COLUMNS) as f32 * (STAGE_W + STAGE_GAP);
                let y = 59. + (i / STAGE_COLUMNS) as f32 * (STAGE_H + STAGE_GAP);
                let rect = c.rect(x, y, STAGE_W, STAGE_H);
                let response = control(
                    ui,
                    rect,
                    ui.scope_id().with(("stage-cell", i)),
                    stage.map_or("Random", |(_, name)| name),
                    i == self.menus.cursor,
                );
                if activated(&response, nav) {
                    clicked = Some(i);
                }
                (rect, stage, response.has_focus())
            })
            .collect();
        if let Some(i) = clicked {
            self.menus.cursor = i;
        }
        for (i, (rect, stage, focused)) in tiles.into_iter().enumerate() {
            let selected = i == self.menus.cursor;
            if selected {
                c.glow(p, rect, GOLD);
            }
            stage_tile(&c, p, rect, stage, self.ui.arenas(), art, &self.root);
            c.rim(
                p,
                rect,
                2.,
                if selected || focused { GOLD } else { STAGE_RIM },
            );
        }
        c.hint(
            p,
            c.rect(640., 673., 0., 0.).min,
            "Random: pick the first tile",
            DIM,
        );
        if !self.save.story.unlocks.tomb_stage_versus {
            c.hint(
                p,
                c.rect(640., 695., 0., 0.).min,
                "Clear a story chapter to unlock the Tomb of Iuchiban.",
                DIM,
            );
        }
        if let Some(i) = clicked.or_else(|| nav.confirm.then_some(self.menus.cursor)) {
            let index = if i == 0 {
                let rng = self.menus.stage_rng.get_or_insert_with(|| {
                    rokugan_sim::rng::Rng::new(self.current_seed ^ 0x1463_1a21)
                });
                rng.int(stages.len() as u32) as usize
            } else {
                i - 1
            };
            self.apply_ui_action(FrameAction::Start(MatchSetup {
                mode,
                fighters: self.menus.fighters.clone(),
                outfits: self.menus.wardrobe.picks(&self.menus.fighters),
                arena: stages[index].0.into(),
            }));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stage_tile(
    c: &Canvas,
    p: &Painter,
    rect: Rect,
    stage: Option<(&str, &str)>,
    arenas: &ArenaTable,
    art: &mut MenuArt,
    root: &Path,
) {
    p.rect_filled(rect, 0, theme::PANEL);
    let inner = rect.shrink((STAGE_INSET + 2.) * c.scale);
    let thumb = Rect::from_min_size(inner.min, vec2(inner.width(), STAGE_IMAGE_H * c.scale));
    p.rect_filled(thumb, 0, STAGE_EMPTY);
    if let Some((id, name)) = stage {
        if let Some(tex) = art.get(p, root, Art::Stage(id)) {
            cover(p, tex, thumb);
        }
        let clip = p.with_clip_rect(inner);
        c.label(
            &clip,
            thumb.left_bottom() + vec2(0., 5.) * c.scale,
            Align2::LEFT_TOP,
            name,
            Face::bold(14.),
            INK,
        );
        let subtitle = arenas
            .get(id)
            .map_or("The Bloodspeaker's resting place", |row| row.sub);
        c.label(
            &clip,
            thumb.left_bottom() + vec2(0., 26.) * c.scale,
            Align2::LEFT_TOP,
            subtitle,
            Face::body(13.),
            STAGE_SUB,
        );
    } else {
        c.label(
            p,
            thumb.center(),
            Align2::CENTER_CENTER,
            "運",
            Face::brush(80.),
            GOLD,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn fighter_panel(
    c: &Canvas,
    p: &Painter,
    x: f32,
    info: &FighterRow,
    bust: Option<&egui::TextureHandle>,
    look: &str,
    slot: usize,
    locked: bool,
) {
    let x = x + PANEL_INSET;
    let w = PANEL_W - 2. * PANEL_INSET;
    let clan = theme::hex_rgb(info.color);
    let portrait_rect = c.rect(x, PANEL_Y + PANEL_MARK + PANEL_INSET, w, PANEL_PORTRAIT_H);
    if let Some(tex) = bust {
        portrait(p, tex, portrait_rect, false, Color32::WHITE);
    } else {
        c.label(
            p,
            portrait_rect.center(),
            Align2::CENTER_CENTER,
            info.mon,
            Face::brush(82.),
            clan,
        );
    }
    let at = |y| c.rect(x, y, 0., 0.).min;
    let name = c.label(
        p,
        at(375.),
        Align2::LEFT_TOP,
        &info.name,
        Face::brush(26.),
        INK,
    );
    if locked {
        c.label(
            p,
            name.right_center() + vec2(6., 0.) * c.scale,
            Align2::LEFT_CENTER,
            "✔",
            Face::body(25.),
            GOLD,
        );
    }
    let title = c.label(
        p,
        at(410.),
        Align2::LEFT_TOP,
        &format!("{} ·", info.title),
        Face::body(13.),
        DIM,
    );
    c.label(
        p,
        title.right_top() + vec2(4., 0.) * c.scale,
        Align2::LEFT_TOP,
        info.clan,
        Face::bold(13.),
        clan,
    );
    let badge = c.rect(x + w - 24., 378., 24., 24.);
    p.rect_filled(badge, 0, OUTFIT_FIELD);
    c.rim(p, badge, 1., clan);
    c.label(
        p,
        badge.center(),
        Align2::CENTER_CENTER,
        info.mon,
        Face::brush(17.),
        clan,
    );
    let weapon = if info.weapon == "fists" {
        "bare hands (kiho)"
    } else {
        info.weapon
    };
    c.label(
        p,
        at(429.),
        Align2::LEFT_TOP,
        &format!("Weapon: {weapon}"),
        Face::body(13.),
        DIM,
    );
    let field = c.rect(x + 55., 449., w - 115., 25.);
    let field_ink = if locked { DIM } else { GOLD };
    c.label(
        p,
        at(461.),
        Align2::LEFT_CENTER,
        &format!("P{} outfit", slot + 1),
        Face::body(13.),
        DIM,
    );
    p.rect_filled(field, 0, OUTFIT_FIELD);
    c.rim(p, field, 1., field_ink);
    c.label(
        &p.with_clip_rect(field.shrink(c.scale)),
        field.left_center() + vec2(6., 0.) * c.scale,
        Align2::LEFT_CENTER,
        look,
        Face::body(13.),
        field_ink,
    );
    let def = rokugan_sim::data::fighter_def(&info.id);
    for (i, special) in def
        .specials
        .iter()
        .chain(std::iter::once(&def.super_move))
        .enumerate()
    {
        let is_super = i == def.specials.len();
        let y = 508. + 37. * i as f32;
        c.label(
            p,
            c.rect(x + 6., y, 0., 0.).min,
            Align2::LEFT_TOP,
            &format!("{}. {}", i + 1, special.name),
            Face::bold(13.),
            if is_super { MENU_GLOW } else { INK },
        );
        let input = if is_super {
            "Rage: C + D".into()
        } else {
            move_notation(special.input.unwrap_or_default(), special.btn)
        };
        c.label(
            p,
            c.rect(x + 20., y + 16., 0., 0.).min,
            Align2::LEFT_TOP,
            &input,
            Face::body(13.),
            GOLD,
        );
    }
}

fn move_notation(input: &str, button: Option<&str>) -> String {
    let (prefix, motion) = input
        .strip_prefix('j')
        .map_or(("", input), |tail| ("(air) ", tail));
    let arrows: String = motion
        .chars()
        .filter_map(|digit| match digit {
            '1' => Some('↙'),
            '2' => Some('↓'),
            '3' => Some('↘'),
            '4' => Some('←'),
            '6' => Some('→'),
            '7' => Some('↖'),
            '8' => Some('↑'),
            '9' => Some('↗'),
            _ => None,
        })
        .collect();
    let button = if button == Some("S") { "Slash" } else { "Kick" };
    format!("{prefix}{arrows} + {button}")
}
