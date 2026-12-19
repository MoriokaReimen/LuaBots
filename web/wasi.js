// The part of WASI preview 1 that the C library of Lua imports: a clock and
// random bytes, but no files and no environment.
"use strict";

miniquad_add_plugin({
  name: "wasi",
  version: 1,
  register_plugin(imports) {
    // Made anew for each call: the old buffer is gone when the memory grows.
    const view = () => new DataView(wasm_memory.buffer);
    const EBADF = 8;
    const wasi = {
      environ_sizes_get(count, size) {
        view().setUint32(count, 0, true);
        view().setUint32(size, 0, true);
        return 0;
      },
      environ_get: () => 0,
      clock_time_get(id, _precision, out) {
        const ms = id === 0 ? Date.now() : performance.now();
        view().setBigUint64(out, BigInt(Math.round(ms * 1e6)), true);
        return 0;
      },
      random_get(ptr, len) {
        crypto.getRandomValues(new Uint8Array(wasm_memory.buffer, ptr, len));
        return 0;
      },
      proc_exit(code) {
        throw new Error(`exit ${code}`);
      },
    };
    for (const name of [
      "fd_close", "fd_fdstat_get", "fd_fdstat_set_flags", "fd_prestat_get",
      "fd_prestat_dir_name", "fd_read", "fd_renumber", "fd_seek", "fd_write",
      "path_open", "path_remove_directory", "path_rename", "path_unlink_file",
    ]) {
      wasi[name] = () => EBADF;
    }
    imports.wasi_snapshot_preview1 = wasi;
  },
});
