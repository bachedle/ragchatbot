const LOAD_TIMEOUT_MS = 20000
const CHALLENGE_TITLE = /just a moment|không vào được trang|attention required/i
const CHALLENGE_BODY = /id=["']challenge-running|cf-chl-widget|checking your connection/i

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms))
}

async function readTab(tabId) {
  const [result] = await chrome.scripting.executeScript({
    target: { tabId },
    func: () => ({
      html: document.documentElement.outerHTML,
      title: document.title,
    }),
  })
  return result?.result
}

async function waitLoaded(tabId, deadline) {
  while (Date.now() < deadline) {
    const tab = await chrome.tabs.get(tabId)
    if (tab.status === 'complete') {
      return
    }
    await sleep(200)
  }
  throw new Error('page timed out')
}

function isChallenge(page) {
  return CHALLENGE_TITLE.test(page.title || '') || CHALLENGE_BODY.test(page.html || '')
}

async function capture(url) {
  if (!/^https?:\/\//i.test(url)) {
    return { url, error: 'only http and https links are supported' }
  }
  let tab
  try {
    tab = await chrome.tabs.create({ url, active: false })
    const deadline = Date.now() + LOAD_TIMEOUT_MS
    await waitLoaded(tab.id, deadline)
    let last = null
    while (Date.now() < deadline) {
      try {
        last = await readTab(tab.id)
      } catch {
        // The tab may be mid-navigation; retry until the deadline.
      }
      if (last && !isChallenge(last)) {
        return { url, html: last.html, title: last.title }
      }
      await sleep(1500)
    }
    return {
      url,
      error: last ? 'the site showed a browser challenge' : 'page did not load',
    }
  } catch (error) {
    return { url, error: error instanceof Error ? error.message : String(error) }
  } finally {
    if (tab?.id) {
      await chrome.tabs.remove(tab.id).catch(() => {})
    }
  }
}

chrome.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  if (message?.type !== 'read-links') {
    return false
  }
  ;(async () => {
    const results = []
    for (const url of message.urls || []) {
      results.push(await capture(url))
    }
    sendResponse(results)
  })()
  return true
})
