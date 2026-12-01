const { app, BrowserWindow, dialog, net, protocol } = require('electron');
const path = require('node:path');
const { pathToFileURL } = require('node:url');

const start = 'showdown://game/index.html';
protocol.registerSchemesAsPrivileged([{
  scheme: 'showdown',
  privileges: { standard: true, secure: true, supportFetchAPI: true, stream: true },
}]);

app.whenReady().then(async () => {
  const game = path.join(__dirname, 'game');
  protocol.handle('showdown', request => {
    const url = new URL(request.url);
    if (url.host !== 'game' || !['HEAD', 'GET'].includes(request.method)) {
      return new Response(null, { status: 403 });
    }
    let segments;
    try { segments = decodeURIComponent(url.pathname).slice(1).split('/'); }
    catch (error) {
      if (error instanceof URIError) return new Response(null, { status: 400 });
      throw error;
    }
    if (segments.some(s => !s || s === '.' || s === '..' || /[:\\\x00]/.test(s))) {
      return new Response(null, { status: 404 });
    }
    return net.fetch(pathToFileURL(path.join(game, ...segments)).href, {
      method: request.method, headers: request.headers,
    });
  });
  const win = new BrowserWindow({
    width: 1280, height: 760, minWidth: 800, minHeight: 480,
    backgroundColor: '#171a20', autoHideMenuBar: true,
    webPreferences: { sandbox: true, contextIsolation: true, nodeIntegration: false },
  });
  win.removeMenu();
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-navigate', (event, url) => {
    const target = new URL(url);
    if (target.protocol !== 'showdown:' || target.host !== 'game') event.preventDefault();
  });
  try { await win.loadURL(start); }
  catch (error) {
    // Closing or reloading the window can cancel the first navigation.
    if (error.code !== 'ERR_ABORTED') throw error;
  }
}).catch(error => {
  console.error(error);
  dialog.showErrorBox('Rokugan Showdown could not start', error.message);
  app.exit(1);
});
app.on('window-all-closed', () => app.quit());
