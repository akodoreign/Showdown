// Execute the .010 handler unchanged; only Electron's window and final file read are mocked.
const fs = require('node:fs');
const path = require('node:path');
const { fileURLToPath } = require('node:url');
const vm = require('node:vm');
const [original, method, url] = process.argv.slice(2);
let handler;
const shell = {
  app: { whenReady: () => Promise.resolve(), on() {} },
  protocol: { registerSchemesAsPrivileged() {}, handle: (_, fn) => { handler = fn; } },
  BrowserWindow: class {
    webContents = { setWindowOpenHandler() {}, on() {} };
    removeMenu() {}
    loadURL() {}
  },
  net: { fetch: file => path.relative(path.join(__dirname, 'game'), fileURLToPath(file)).split(path.sep).join('/') },
};
vm.runInNewContext(fs.readFileSync(original, 'utf8'), {
  __dirname, require: id => id === 'electron' ? shell : require(id), URL, Response, console,
});
setImmediate(() => {
  const result = handler({ method, url, headers: {} });
  console.log(result instanceof Response ? result.status : result);
});
