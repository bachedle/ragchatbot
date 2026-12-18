const CHANNEL = 'ragchatbot-quote-desk'

window.addEventListener('message', async (event) => {
  if (event.source !== window || event.origin !== location.origin) {
    return
  }
  const data = event.data
  if (!data || data.channel !== CHANNEL) {
    return
  }
  if (data.type === 'ping') {
    window.postMessage({ channel: CHANNEL, type: 'pong', id: data.id }, event.origin)
    return
  }
  if (data.type === 'read-links') {
    try {
      const results = await chrome.runtime.sendMessage({
        type: 'read-links',
        urls: data.urls,
      })
      window.postMessage(
        { channel: CHANNEL, type: 'read-links-result', id: data.id, results },
        event.origin,
      )
    } catch (error) {
      window.postMessage(
        {
          channel: CHANNEL,
          type: 'read-links-result',
          id: data.id,
          error: error instanceof Error ? error.message : String(error),
        },
        event.origin,
      )
    }
  }
})
