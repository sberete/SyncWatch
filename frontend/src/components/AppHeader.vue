<script setup>
// Sticky top navigation bar: logo, nav links, locale switcher, search box,
// notification bell, and the account dropdown (profile/friends/logout).
import { ref, watch, onMounted, onBeforeUnmount } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { BASE_URL, logout as apiLogout } from '../services/api'
import { useAuth } from '../services/auth'
import { useGuest } from '../services/guest'
import { useCurrentUser } from '../services/currentUser'
import { avatarSrc } from '../services/format'
import LocaleSwitcher from './LocaleSwitcher.vue'
import NotificationBell from './NotificationBell.vue'

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const { token, clearToken } = useAuth()
const { guestToken } = useGuest()
const { user, load: loadUser } = useCurrentUser()

const query = ref(route.query.q || '')
const scrolled = ref(false)
const menuOpen = ref(false)
const menu = ref(null)

// Keeps the search field in sync when arriving on /search via a link or browser history.
watch(() => route.query.q, (q) => {
  query.value = q || ''
})

watch(token, loadUser)

// Toggles the solid header background once the page has scrolled a bit.
function onScroll() {
  scrolled.value = window.scrollY > 10
}

// Closes the account dropdown when clicking anywhere outside it.
function onClickOutside(event) {
  if (menu.value && !menu.value.contains(event.target)) {
    menuOpen.value = false
  }
}

onMounted(() => {
  loadUser()
  window.addEventListener('scroll', onScroll, { passive: true })
  document.addEventListener('click', onClickOutside)
})

onBeforeUnmount(() => {
  window.removeEventListener('scroll', onScroll)
  document.removeEventListener('click', onClickOutside)
})

// Navigates to the search page with the current query.
function handleSearch() {
  const q = query.value.trim()
  if (q) router.push({ path: '/search', query: { q } })
}

// Logs out server-side (best-effort) and clears the local session.
async function handleLogout() {
  menuOpen.value = false
  try {
    await apiLogout(token.value)
  } catch {
    // Token already invalid/expired server-side, clear it locally anyway.
  }
  clearToken()
  router.push('/login')
}
</script>

<template>
  <header class="header" :class="{ solid: scrolled || route.path !== '/' }">
    <router-link to="/" class="logo" :aria-label="t('nav.homeAria')">
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>
      <span>SyncWatch</span>
    </router-link>

    <!-- Guests get the same navigation: they have a session (a throwaway
         account) and the rooms page works for them, so hiding "Salles"
         made them look like second-class visitors. -->
    <nav v-if="token || guestToken" class="nav">
      <router-link to="/" exact-active-class="active">{{ t('nav.home') }}</router-link>
      <!-- No "Amis" here: friends live in the account menu, which the profile
           page also opens. One entry point, not two. -->
      <router-link to="/rooms" active-class="active">{{ t('nav.rooms') }}</router-link>
    </nav>

    <div class="spacer"></div>

    <LocaleSwitcher />

    <form v-if="token || guestToken" class="search" role="search" @submit.prevent="handleSearch">
      <svg viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="11" cy="11" r="7" fill="none" stroke="currentColor" stroke-width="2" />
        <path d="m20 20-3.5-3.5" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
      </svg>
      <input v-model="query" type="search" :placeholder="t('nav.searchPlaceholder')" maxlength="100" :aria-label="t('nav.searchAria')" />
    </form>

    <NotificationBell v-if="token" />

    <div v-if="token" ref="menu" class="account">
      <button class="avatar-btn" :aria-expanded="menuOpen" :aria-label="t('nav.accountMenuAria')" @click="menuOpen = !menuOpen">
        <img :src="avatarSrc(BASE_URL, user?.avatar_url)" alt="" />
      </button>
      <div v-if="menuOpen" class="dropdown">
        <p v-if="user" class="dropdown-user">{{ user.username }}</p>
        <router-link to="/profile" @click="menuOpen = false">{{ t('nav.myProfile') }}</router-link>
        <router-link to="/friends" @click="menuOpen = false">{{ t('nav.myFriends') }}</router-link>
        <button @click="handleLogout">{{ t('nav.logout') }}</button>
      </div>
    </div>

    <template v-else>
      <!-- A guest is browsing with a throwaway session: the header still
           invites them to sign in, and says so rather than pretending
           they are anonymous. -->
      <span v-if="guestToken" class="guest-badge">{{ t('nav.guestBadge') }}</span>
      <router-link to="/login" class="btn btn-ghost btn-sm">{{ t('nav.login') }}</router-link>
      <router-link to="/signup" class="btn btn-primary btn-sm">{{ t('nav.signup') }}</router-link>
    </template>
  </header>
</template>

<style scoped>
.header {
  position: fixed;
  inset: 0 0 auto;
  z-index: 50;
  height: var(--header-h);
  display: flex;
  align-items: center;
  gap: 1.5rem;
  padding: 0 var(--gutter);
  background: linear-gradient(to bottom, rgba(20, 18, 15, 0.9), transparent);
  transition: background 0.25s;
}

.header.solid {
  background: rgba(20, 18, 15, 0.94);
  backdrop-filter: blur(12px);
  border-bottom: 1px solid var(--border);
}

.logo {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  font-family: var(--serif);
  font-weight: 400;
  font-size: 1.35rem;
  color: var(--text-h);
  letter-spacing: 0.01em;
}

.logo:hover {
  text-decoration: none;
}

.logo svg {
  width: 26px;
  height: 26px;
  padding: 4px;
  fill: var(--accent-ink);
  background: var(--accent);
  border-radius: 2px;
}

.nav {
  display: flex;
  gap: 1.25rem;
}

.nav a {
  color: var(--text);
  font-weight: 500;
  font-size: 0.72rem;
  text-transform: uppercase;
  letter-spacing: 0.14em;
}

.nav a:hover,
.nav a.active {
  color: var(--text-h);
  text-decoration: none;
}

.spacer {
  flex: 1;
}

.search {
  position: relative;
  width: min(320px, 100%);
}

.search svg {
  position: absolute;
  left: 0.75rem;
  top: 50%;
  width: 18px;
  height: 18px;
  transform: translateY(-50%);
  color: var(--text);
  pointer-events: none;
}

.search input {
  width: 100%;
  padding: 0.5rem 0.9rem 0.5rem 2.4rem;
  border: 1px solid var(--border);
  border-radius: 999px;
  font: inherit;
  font-size: 0.9rem;
  color: var(--text-h);
  background: rgba(28, 25, 22, 0.88);
}

.search input:focus {
  outline: none;
  border-color: var(--accent);
}

.guest-badge {
  font-size: 0.75rem;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--text-muted, #a8a29a);
  border: 1px solid var(--border, #3a332a);
  border-radius: 999px;
  padding: 0.2rem 0.6rem;
}

.account {
  position: relative;
  flex-shrink: 0;
}

.avatar-btn {
  padding: 0;
  flex-shrink: 0;
  border: 2px solid transparent;
  border-radius: 50%;
  background: none;
  cursor: pointer;
  transition: border-color 0.15s;
}

.avatar-btn:hover,
.avatar-btn[aria-expanded='true'] {
  border-color: var(--accent);
}

.avatar-btn img {
  width: 36px;
  height: 36px;
  border-radius: 50%;
  object-fit: cover;
  background: var(--bg-hover);
}

.dropdown {
  position: absolute;
  right: 0;
  top: calc(100% + 0.5rem);
  min-width: 180px;
  display: flex;
  flex-direction: column;
  padding: 0.4rem;
  background: var(--bg-elevated);
  border: 1px solid var(--border);
  border-radius: var(--radius);
  box-shadow: var(--shadow);
}

.dropdown-user {
  padding: 0.5rem 0.75rem;
  font-weight: 700;
  color: var(--text-h);
  border-bottom: 1px solid var(--border);
  margin-bottom: 0.25rem;
}

.dropdown a,
.dropdown button {
  padding: 0.5rem 0.75rem;
  border: none;
  border-radius: 6px;
  font: inherit;
  font-size: 0.9rem;
  text-align: left;
  color: var(--text-h);
  background: none;
  cursor: pointer;
}

.dropdown a:hover,
.dropdown button:hover {
  background: var(--bg-hover);
  text-decoration: none;
}

.dropdown button {
  color: var(--danger);
}

@media (max-width: 720px) {
  .header {
    gap: 0.75rem;
  }

  .logo span,
  .nav {
    display: none;
  }

  .search {
    flex: 1;
  }

  .spacer {
    display: none;
  }
}
</style>
