// App route table and the global navigation guard (auth required / guest
// only). Heavy views (video player, rooms, search) are dynamically
// imported so they don't bloat the initial bundle.
import { createRouter, createWebHistory } from 'vue-router'
import FriendsView from '../views/FriendsView.vue'
import HomeView from '../views/HomeView.vue'
import LoginView from '../views/LoginView.vue'
import ForgotPasswordView from '../views/ForgotPasswordView.vue'
import ResetPasswordView from '../views/ResetPasswordView.vue'
import CatalogueView from '../views/CatalogueView.vue'
import OAuthCallbackView from '../views/OAuthCallbackView.vue'
import ProfileView from '../views/ProfileView.vue'
import SignupView from '../views/SignupView.vue'
import { useAuth } from '../services/auth'
import { useGuest } from '../services/guest'

// meta.requiresAuth  : redirects to /login if there is no token.
// meta.guestOnly     : redirects to / if already logged in (login, signup).
// meta.bare          : full-screen page with no header (auth forms).
// meta.needsIdentity : open to everyone, but a guest session is created
//                      before entering when nobody is signed in (rooms:
//                      the socket, the member list and the chat all need
//                      a user id). Browsing and watching never need one.
const router = createRouter({
  history: createWebHistory(),
  routes: [
    { path: '/', component: HomeView },
    { path: '/login', component: LoginView, meta: { guestOnly: true, bare: true } },
    { path: '/signup', component: SignupView, meta: { guestOnly: true, bare: true } },
    { path: '/forgot-password', component: ForgotPasswordView, meta: { guestOnly: true, bare: true } },
    // No guestOnly here: someone already signed in on this device may still
    // be following a link sent to another one.
    { path: '/reset-password', component: ResetPasswordView, meta: { bare: true } },
    { path: '/oauth/callback', component: OAuthCallbackView, meta: { bare: true } },
    // Public on purpose: the catalogue, the media pages and playback are
    // readable without an account (the account is what saves your progress).
    { path: '/catalogue', component: CatalogueView },
    { path: '/profile', component: ProfileView, meta: { requiresAuth: true } },
    { path: '/friends', component: FriendsView, meta: { requiresAuth: true } },
    {
      path: '/search',
      component: () => import('../views/SearchView.vue'),
    },
    // Dynamic import: hls.js (~500 KB) is only loaded when a player is opened.
    {
      path: '/watch/:provider/:id',
      component: () => import('../views/WatchView.vue'),
    },
    {
      path: '/rooms',
      component: () => import('../views/RoomsView.vue'),
      meta: { needsIdentity: true },
    },
    {
      path: '/room/:code',
      component: () => import('../views/RoomView.vue'),
      meta: { needsIdentity: true },
    },
    {
      path: '/privacy',
      component: () => import('../views/PrivacyView.vue'),
    },
    {
      path: '/terms',
      component: () => import('../views/TermsView.vue'),
    },
    {
      path: '/status',
      component: () => import('../views/StatusView.vue'),
    },
    { path: '/media', redirect: '/' },
    { path: '/:pathMatch(.*)*', redirect: '/' },
  ],
  scrollBehavior(to, from, savedPosition) {
    return savedPosition || { top: 0 }
  },
})

// Enforces the requiresAuth/guestOnly rules before every navigation.
router.beforeEach(async (to) => {
  const { token } = useAuth()
  if (to.meta.requiresAuth && !token.value) {
    return { path: '/login', query: { redirect: to.fullPath } }
  }
  if (to.meta.guestOnly && token.value) {
    return '/'
  }
  // Rooms need an identity. Signing up first would lose the invite link,
  // so an anonymous visitor gets a guest session instead, created here so
  // the room view can connect its socket on mount.
  if (to.meta.needsIdentity && !token.value) {
    const { ensure } = useGuest()
    try {
      await ensure()
    } catch {
      // Guest sessions unavailable (rate limit, backend down): fall back to
      // the sign-in page rather than entering a room that cannot connect.
      return { path: '/login', query: { redirect: to.fullPath } }
    }
  }
})

export default router
