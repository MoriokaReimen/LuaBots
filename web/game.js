// What the game needs from the page besides gl.js: the dialogs of Save and Load,
// the player's code in the browser storage, the clipboard and some keys
// (specs/web-version/requirement.md).
"use strict";

{
  const KEY = "luabots/player.lua";
  // The values of `luabots_answer`.
  const SAVED = 1, NOT_SAVED = 2, OPENED = 3;
  // The answers of the dialogs that the game has not asked for yet, and the
  // one it has asked for last: the kind, the name of the file and, for OPENED,
  // its bytes (null when the browser cannot read it).
  const answers = [];
  let answer;
  // The bytes that the game takes next with `luabots_take`.
  let given;
  // Whether a Save has not ended yet.
  let saving = false;

  /** The text of the game at `ptr`; a byte order mark stays part of it. */
  function text(ptr, len) {
    const bytes = new Uint8Array(wasm_memory.buffer, ptr, len);
    return new TextDecoder("utf-8", { ignoreBOM: true }).decode(bytes);
  }

  /** Keeps `bytes` for `luabots_take`; returns their length, -1 for null. */
  function give(bytes) {
    given = bytes;
    return bytes ? bytes.length : -1;
  }

  /** Gives the browser `code` as a download with the file name `name` (FR-13). */
  function download(name, code) {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([code]));
    link.download = name;
    link.click();
    // The browser may ask for a place before it reads the URL.
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  }

  /** Writes `code` to the file that the player chooses (FR-5); `name` is the
   * one that the dialog suggests. */
  async function save(name, code) {
    let file;
    try {
      if (window.showSaveFilePicker) {
        file = await showSaveFilePicker({
          suggestedName: name,
          types: [{ description: "Lua", accept: { "text/x-lua": [".lua"] } }],
        });
        const stream = await file.createWritable();
        await stream.write(code);
        await stream.close();
      } else {
        download(name, code);
      }
    } catch (error) {
      if (!file && error.name === "AbortError") return; // closed (FR-14)
      answers.push({ kind: NOT_SAVED, name: file?.name ?? name });
      return;
    }
    try {
      localStorage.setItem(KEY, code);
    } catch { /* full or turned off: the file is saved all the same (FR-15) */ }
    answers.push({ kind: SAVED, name: file?.name ?? name });
  }

  // The dialog of Load (FR-6).
  const input = document.createElement("input");
  input.type = "file";
  input.accept = ".lua";
  input.addEventListener("change", async () => {
    const [file] = input.files;
    const buffer = await file.arrayBuffer().catch(() => null);
    answers.push({ kind: OPENED, name: file.name, bytes: buffer && new Uint8Array(buffer) });
  });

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
        luabots_save(name, nameLen, code, codeLen) {
          if (saving) return; // e.g. a double click: the browser refuses a second dialog
          saving = true;
          save(text(name, nameLen), text(code, codeLen)).finally(() => { saving = false; });
        },
        luabots_open() {
          input.value = ""; // else the same file again is no change
          input.click();
        },
        luabots_answer() {
          answer = answers.shift();
          return answer ? answer.kind : 0;
        },
        luabots_name() {
          return give(new TextEncoder().encode(answer.name));
        },
        luabots_load() {
          if (answer) return give(answer.bytes);
          let code = null;
          try {
            code = localStorage.getItem(KEY);
          } catch { /* turned off: no code */ }
          return give(code === null ? null : new TextEncoder().encode(code));
        },
        luabots_take(ptr) {
          new Uint8Array(wasm_memory.buffer, ptr, given.length).set(given);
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
