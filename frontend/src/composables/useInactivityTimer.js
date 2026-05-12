/**
 * useInactivityTimer.js
 *
 * Auto-logout after a period of no user interaction.
 * Resets on any mouse move, click, keypress, or touch.
 *
 * Usage:
 *   const { start, stop } = useInactivityTimer(30 * 60 * 1000, onTimeout)
 *   start()   // begin watching
 *   stop()    // cancel (call on logout / unmount)
 */
export function useInactivityTimer(timeoutMs, onTimeout) {
  let timer = null

  const EVENTS = ['mousemove', 'mousedown', 'keydown', 'touchstart', 'scroll']

  function reset() {
    clearTimeout(timer)
    timer = setTimeout(onTimeout, timeoutMs)
  }

  function start() {
    EVENTS.forEach(e => window.addEventListener(e, reset, { passive: true }))
    reset()
  }

  function stop() {
    clearTimeout(timer)
    EVENTS.forEach(e => window.removeEventListener(e, reset))
  }

  return { start, stop }
}
