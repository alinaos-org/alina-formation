const { app, BrowserWindow, ipcMain, session } = require('electron')
const { spawn } = require('node:child_process')
const { createInterface } = require('node:readline')
const { join } = require('node:path')
const { pathToFileURL } = require('node:url')
const smoke = process.argv.includes('--smoke')
const page = pathToFileURL(join(__dirname, '../../ui/dist/index.html')).href
const packaged = join(__dirname, 'formation-engine')
const executable = require('node:fs').existsSync(packaged)
  ? packaged
  : join(__dirname, '../../target/debug/formation')
app.setName('Formation Preview')
app.enableSandbox()
app
  .whenReady()
  .then(async () => {
    session.defaultSession.setPermissionRequestHandler((_window, _permission, accept) => accept(false))
    session.defaultSession.webRequest.onBeforeRequest((details, callback) => {
      callback({ cancel: !details.url.startsWith('file:') && !details.url.startsWith('data:') })
    })
    session.defaultSession.webRequest.onHeadersReceived((details, callback) => {
      callback({
        responseHeaders: {
          ...details.responseHeaders,
          'Content-Security-Policy': [
            "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; font-src data:; img-src data:",
          ],
        },
      })
    })
    const win = new BrowserWindow({
      width: 1440,
      height: 940,
      minWidth: 800,
      minHeight: 620,
      show: !smoke,
      autoHideMenuBar: true,
      title: 'Formation',
      backgroundColor: '#101317',
      webPreferences: {
        preload: join(__dirname, 'preload.cjs'),
        sandbox: true,
        contextIsolation: true,
        nodeIntegration: false,
      },
    })
    win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
    win.webContents.on('will-navigate', (event) => event.preventDefault())
    const child = spawn(executable, [], { env: {}, stdio: ['pipe', 'pipe', 'ignore'] })
    const pending = []
    function close() {
      for (const item of pending.splice(0)) item.reject(Error('Engine stopped'))
      child.kill()
    }
    child.once('error', close)
    child.once('exit', close)
    child.stdin.on('error', close)
    createInterface({ input: child.stdout }).on('line', (line) => {
      const item = pending.shift()
      if (!item) return close()
      try {
        item.resolve(JSON.parse(line))
      } catch {
        item.reject(Error('Invalid engine response'))
        close()
      }
    })
    ipcMain.handle('formation:exchange', (event, frame) => {
      if (
        event.senderFrame !== win.webContents.mainFrame ||
        event.senderFrame.url !== page ||
        typeof frame !== 'string' ||
        /[\r\n]/.test(frame) ||
        Buffer.byteLength(frame) > 32768 ||
        pending.length >= 16 ||
        !child.stdin.writable
      )
        throw Error('Unavailable or invalid request')
      return new Promise((resolve, reject) => {
        pending.push({ resolve, reject })
        child.stdin.write(frame + '\n')
      })
    })
    win.on('closed', close)
    await win.loadURL(page)
    if (smoke) {
      const ok = await win.webContents.executeJavaScript(`(async()=>{
      const answer=await window.formation.exchange('{"v":1,"run":"test","op":"start","input":{"app":"architecture","models":["qwen"],"prompt":"test","sources":[]}}')
      return answer.data?.accepted && document.querySelectorAll("article").length===2
    })()`)
      console.log('Electron preview smoke', ok)
      win.close()
      app.exit(ok ? 0 : 1)
    }
  })
  .catch((error) => {
    console.error(error)
    app.exit(1)
  })
app.on('window-all-closed', () => app.quit())
