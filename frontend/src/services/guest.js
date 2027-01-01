// Guest sessions: browsing the catalogue needs no account at all, but
// watching in a room or chatting does need a server identity (the socket,
// the member list and the chat all key on a user id). So the first time an
// anonymous visitor needs one, we create a throwaway account and keep its
// token apart from the real session token: signing in later must not be
// confused with "already logged in as a guest".
import { computed, ref } from 'vue'
import { BASE_URL } from './api'
import { useAuth } from './auth'

const TOKEN_KEY = 'guestToken'
const NAME_KEY = 'guestName'

const guestToken = ref(localStorage.getItem(TOKEN_KEY))
const guestName = ref(localStorage.getItem(NAME_KEY) || '')
// One in-flight request at most: two components asking at once must not
// create two guest accounts.
let pending = null

export function useGuest() {
  // Creates the guest session on first use, then reuses it for the visit.
  async function ensure() {
    if (guestToken.value) return guestToken.value
    if (pending) return pending

    pending = (async () => {
      const res = await fetch(`${BASE_URL}/api/auth/guest`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: '{}',
      })
      if (!res.ok) throw new Error('guest session unavailable')
      const body = await res.json()
      guestToken.value = body.token
      guestName.value = body.user?.username || ''
      localStorage.setItem(TOKEN_KEY, body.token)
      localStorage.setItem(NAME_KEY, guestName.value)
      return body.token
    })()

    try {
      return await pending
    } finally {
      pending = null
    }
  }

  function clear() {
    guestToken.value = null
    guestName.value = ''
    localStorage.removeItem(TOKEN_KEY)
    localStorage.removeItem(NAME_KEY)
  }

  return { guestToken, guestName, ensure, clear }
}

// The token to act as for a viewer: the real session when signed in,
// otherwise the guest one. `isGuest` drives the "create an account" invites.
export function useViewer() {
  const { token } = useAuth()
  const { guestToken, ensure } = useGuest()

  const viewerToken = computed(() => token.value || guestToken.value)
  const isGuest = computed(() => !token.value && !!guestToken.value)

  return { viewerToken, isGuest, ensure }
}
