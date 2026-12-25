const { contextBridge, ipcRenderer } = require('electron')
contextBridge.exposeInMainWorld('formation', {
  exchange: (frame) => ipcRenderer.invoke('formation:exchange', frame),
})
