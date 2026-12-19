// What the game needs from the page besides gl.js: the player's code in the
// browser storage, the clipboard and some keys (specs/web-version/requirement.md).
"use strict";

{
  const KEY = "luabots/player.lua";
  // The bytes that `luabots_load` has read, for `luabots_take`.
  let stored;

  /** Types the character of the keyboard layout (FR-9): gl.js sends a space
   * for Space even after a dead key, and lets Firefox open Quick Find on
   * Quote and Slash. */
  function typeKey(event) {
    if (!["Quote", "Slash", "Space"].includes(event.code)) return;
    event.stopImmediatePropagation(); // gl.js does not see the key
    // A dead key has a longer name; the browser needs it for the next key.
    if ([...event.key].length !== 1) return;
    event.preventDefault(); // Quick Find in Firefox
    if (!event.ctrlKey && !event.metaKey) wasm_exports.key_press(event.key.codePointAt(0));
  }

  miniquad_add_plugin({
    name: "luabots",
    version: 1,
    register_plugin(imports) {
      Object.assign(imports.env, {
        luabots_save(ptr, len) {
          const code = new TextDecoder().decode(new Uint8Array(wasm_memory.buffer, ptr, len));
          try {
            localStorage.setItem(KEY, code);
            return true;
          } catch {
            return false; // full or turned off
          }
        },
        luabots_load() {
          let code = null;
          try {
            code = localStorage.getItem(KEY);
          } catch { /* turned off: no code */ }
          if (code === null) return -1;
          stored = new TextEncoder().encode(code);
          return stored.length;
        },
        luabots_take(ptr) {
          new Uint8Array(wasm_memory.buffer, ptr, stored.length).set(stored);
        },
        // gl.js would write its text at the next copy event, one key press
        // too late (FR-10).
        sapp_set_clipboard(ptr, len) {
          navigator.clipboard?.writeText(UTF8ToString(ptr, len))
            .catch((error) => console.warn(`copy: ${error.message}`));
        },
      });
    },
    on_init() {
      canvas.addEventListener("keydown", typeKey, { capture: true });
    },
  });
}
