// Presentation-comfort options (screen shake, screen flash), persisted per browser.
// Audio volumes and voice language live in audio.js under 'rs_audio'.
const KEY = 'rs_settings';
const DEFAULTS = { shake: true, flash: true };
function load() {
  try { return { ...DEFAULTS, ...(JSON.parse(localStorage.getItem(KEY)) ?? {}) }; }
  catch { return { ...DEFAULTS }; }
}
export const settings = {
  ...load(),
  save() { try { localStorage.setItem(KEY, JSON.stringify({ shake: this.shake, flash: this.flash })); } catch { /* storage unavailable */ } },
  set(key, value) { this[key] = value; this.save(); },
};
