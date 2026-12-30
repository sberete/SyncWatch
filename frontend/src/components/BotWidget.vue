<script setup>
// Floating film bot: a small animated robot in the bottom-right corner.
// Click it and a panel opens with a wish field and three suggestions.
//
// One component for both entry points: on the home page the answer is
// personal, in a watch room it is also posted in the chat by the backend
// (and the room owner can start a pick with the "play" event).
//
// Everything is drawn with SVG and CSS - no animation library - and all
// the motion is switched off for anyone who asked their system for
// reduced motion.
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { askBot, askRoomBot } from '../services/api'
import { useAuth } from '../services/auth'
import { PROVIDER_LABELS } from '../services/format'

const props = defineProps({
  // 'room' posts the answer in the room chat and allows starting a pick.
  mode: { type: String, default: 'home' },
  roomCode: { type: String, default: '' },
  canPlay: { type: Boolean, default: false },
  // CSS selector of a slot to dock the panel into (rooms: the chat column).
  // Empty = the panel floats above the robot (home page).
  panelTarget: { type: String, default: '' },
})

const emit = defineEmits(['play'])

const { t, locale } = useI18n()
const { token } = useAuth()

const open = ref(false)
const wishes = ref('')
const picks = ref([])
const loading = ref(false)
const error = ref('')

// The little speech bubble: shown a few seconds after the page loads, then
// it goes away for good (once the panel has been opened once). Nothing
// that keeps nagging.
const bubble = ref(false)
let bubbleTimer = null

onMounted(() => {
  bubbleTimer = setTimeout(() => { bubble.value = true }, 2500)
})

onBeforeUnmount(() => {
  clearTimeout(bubbleTimer)
})

// Opens the panel and dismisses the bubble.
function toggle() {
  open.value = !open.value
  bubble.value = false
}

async function ask() {
  const text = wishes.value.trim()
  if (!text || loading.value) return

  loading.value = true
  error.value = ''
  picks.value = []
  try {
    const answer = props.mode === 'room'
      ? await askRoomBot(token.value, props.roomCode, text, locale.value)
      : await askBot(token.value, text, locale.value)
    picks.value = answer.picks
    wishes.value = ''
  } catch (err) {
    error.value = explain(err)
  } finally {
    loading.value = false
  }
}

// Catalogue titles often already contain the year ("Metropolis (1927)"):
// don't print it twice.
function showYear(pick) {
  return Boolean(pick.year) && !pick.title.includes(String(pick.year))
}

// The backend answers with a short code ("bot_not_configured"...), so the
// sentence itself stays in the user's language.
function explain(err) {
  const keys = {
    bot_not_configured: 'bot.disabled',
    bot_rate_limited: 'bot.rateLimited',
    bot_no_match: 'bot.noMatch',
    not_in_room: 'bot.notInRoom',
  }
  return keys[err.message] ? t(keys[err.message]) : t('bot.error')
}
</script>

<template>
  <div class="bot" :class="mode">
    <!-- The speech bubble: a nudge, not a modal. -->
    <p v-if="bubble && !open" class="bot-bubble">{{ t('bot.bubble') }}</p>

    <!-- The panel: docked in the chat column in a room, floating above the
         robot on the home page. Teleport keeps the markup in one place. -->
    <Teleport :to="panelTarget || 'body'" :disabled="!panelTarget">
    <section v-if="open" class="bot-panel" :class="{ docked: panelTarget }" role="dialog" :aria-label="t('bot.title')">
      <header class="bot-panel-head">
        <h2>🎬 {{ t('bot.title') }}</h2>
        <button class="bot-close" type="button" :aria-label="t('bot.close')" @click="toggle">×</button>
      </header>
      <p class="muted bot-sub">{{ t('bot.subtitle') }}</p>

      <form class="bot-form" @submit.prevent="ask">
        <input
          v-model="wishes"
          class="input"
          type="text"
          maxlength="300"
          :placeholder="t('bot.placeholder')"
          :disabled="loading"
        />
        <button type="submit" class="btn btn-primary btn-sm" :disabled="loading || !wishes.trim()">
          {{ loading ? t('bot.thinking') : t('bot.ask') }}
        </button>
      </form>

      <p v-if="error" class="msg-error">{{ error }}</p>

      <ul v-if="picks.length" class="bot-picks">
        <li v-for="pick in picks" :key="`${pick.provider}:${pick.id}`">
          <img v-if="pick.thumbnail" :src="pick.thumbnail" alt="" />
          <span v-else class="bot-thumb-empty" aria-hidden="true">🎞️</span>
          <span class="bot-pick-body">
            <span class="bot-pick-title">
              {{ pick.title }}<template v-if="showYear(pick)"> ({{ pick.year }})</template>
            </span>
            <span class="bot-pick-why">{{ pick.why }}</span>
            <span class="bot-pick-actions">
              <router-link
                :to="`/watch/${pick.provider}/${encodeURIComponent(pick.id)}`"
                class="bot-link"
              >
                {{ t('bot.watch') }}
              </router-link>
              <button
                v-if="mode === 'room' && canPlay"
                type="button"
                class="btn btn-ghost btn-sm"
                @click="emit('play', pick)"
              >
                {{ t('bot.play') }}
              </button>
              <span class="muted bot-source">{{ PROVIDER_LABELS[pick.provider] }}</span>
            </span>
          </span>
        </li>
      </ul>
    </section>
    </Teleport>

    <!-- The robot itself. In a room the panel is docked in the chat column,
         so the robot steps aside while it is open (the panel has its own
         close button) and never sits on top of the chat input. -->
    <button
      v-if="!(mode === 'room' && open)"
      type="button"
      class="bot-fab"
      :aria-label="t('bot.open')"
      :aria-expanded="open"
      @click="toggle"
    >
      <svg class="bot-face" viewBox="0 0 64 64" aria-hidden="true">
        <defs>
          <linearGradient id="bot-body" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color="#ecc07a" />
            <stop offset="100%" stop-color="#b8832f" />
          </linearGradient>
        </defs>
        <!-- antenna -->
        <line x1="32" y1="6" x2="32" y2="13" stroke="#e8d6b4" stroke-width="3" stroke-linecap="round" />
        <circle class="bot-antenna" cx="32" cy="6" r="4" fill="#f7d070" />
        <!-- ears -->
        <rect x="3" y="28" width="6" height="12" rx="3" fill="#d9a44b" />
        <rect x="55" y="28" width="6" height="12" rx="3" fill="#d9a44b" />
        <!-- head -->
        <rect x="9" y="14" width="46" height="40" rx="15" fill="url(#bot-body)" />
        <!-- screen -->
        <rect x="15" y="21" width="34" height="26" rx="10" fill="#0b0b12" />
        <!-- eyes -->
        <g class="bot-eyes">
          <circle cx="25" cy="32" r="4.2" fill="#f7e7c6" />
          <circle cx="39" cy="32" r="4.2" fill="#f7e7c6" />
        </g>
        <!-- smile -->
        <path d="M27 41 Q32 44.5 37 41" stroke="#f7e7c6" stroke-width="2.4" fill="none" stroke-linecap="round" />
      </svg>
    </button>
  </div>
</template>

<style scoped>
.bot {
  position: fixed;
  right: 1.25rem;
  /* In a room the chat composer sits at the bottom: the robot floats just
     above it instead of covering it. */
  bottom: 1.25rem;
  z-index: 40;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 0.6rem;
  pointer-events: none;
}

.bot.room {
  bottom: 5.5rem;
}

.bot > * {
  pointer-events: auto;
}

/* --- the robot button --- */
.bot-fab {
  width: 64px;
  height: 64px;
  padding: 6px;
  border: 1px solid var(--border);
  border-radius: 50%;
  background: rgba(28, 25, 22, 0.94);
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45), 0 0 0 0 rgba(217, 164, 75, 0.45);
  cursor: pointer;
  animation: bot-float 4s ease-in-out infinite, bot-glow 3.6s ease-out infinite;
  transition: transform 0.2s ease;
}

.bot-fab:hover {
  transform: translateY(-2px) scale(1.04);
}

.bot-face {
  width: 100%;
  height: 100%;
  display: block;
}

.bot-antenna {
  animation: bot-blink-light 2.4s ease-in-out infinite;
}

.bot-eyes {
  transform-origin: 32px 32px;
  animation: bot-eyes-blink 5s infinite;
}

/* --- the speech bubble --- */
.bot-bubble {
  max-width: 220px;
  padding: 0.5rem 0.75rem;
  border-radius: 10px 10px 2px 10px;
  background: var(--bg-elevated, #1c1916);
  border: 1px solid var(--border);
  color: var(--text-h);
  font-size: 0.85rem;
  line-height: 1.3;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  animation: bot-bubble-in 0.35s ease-out both;
}

/* --- the panel --- */
.bot-panel {
  width: min(360px, calc(100vw - 2.5rem));
  max-height: min(70vh, 520px);
  overflow-y: auto;
  padding: 1rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: rgba(28, 25, 22, 0.97);
  box-shadow: 0 18px 50px rgba(0, 0, 0, 0.55);
  display: flex;
  flex-direction: column;
  gap: 0.7rem;
  animation: bot-panel-in 0.22s ease-out both;
}

.bot-panel.docked {
  position: static;
  width: 100%;
  max-height: 45vh;
  box-shadow: none;
  animation: none;
  padding: 0.75rem;
}

/* In the narrow chat column the field and the button stack instead of
   squeezing each other. */
.bot-panel.docked .bot-form {
  flex-direction: column;
}

.bot-panel.docked .bot-form .btn {
  width: 100%;
}

.bot-panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.5rem;
}

.bot-panel-head h2 {
  font-size: 1rem;
}

.bot-close {
  border: none;
  background: transparent;
  color: var(--text);
  font-size: 1.4rem;
  line-height: 1;
  cursor: pointer;
  padding: 0 0.2rem;
}

.bot-sub {
  font-size: 0.85rem;
  margin-top: -0.35rem;
}

.bot-form {
  display: flex;
  gap: 0.5rem;
}

.bot-form .input {
  flex: 1;
  min-width: 0;
}

.bot-picks {
  list-style: none;
  padding: 0;
  margin: 0;
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
}

.bot-picks li {
  display: flex;
  gap: 0.6rem;
}

.bot-picks img,
.bot-thumb-empty {
  width: 48px;
  height: 72px;
  object-fit: cover;
  border-radius: 6px;
  flex-shrink: 0;
  background: var(--bg-hover);
  display: flex;
  align-items: center;
  justify-content: center;
}

.bot-pick-body {
  display: flex;
  flex-direction: column;
  gap: 0.15rem;
  min-width: 0;
}

.bot-pick-title {
  color: var(--text-h);
  font-weight: 600;
  font-size: 0.9rem;
}

.bot-pick-why {
  font-size: 0.8rem;
  line-height: 1.35;
}

.bot-pick-actions {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  margin-top: 0.15rem;
}

.bot-link {
  font-size: 0.8rem;
  font-weight: 600;
}

.bot-source {
  font-size: 0.7rem;
  margin-left: auto;
}

/* --- animations --- */
@keyframes bot-float {
  0%, 100% { transform: translateY(0); }
  50% { transform: translateY(-4px); }
}

@keyframes bot-glow {
  0% { box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45), 0 0 0 0 rgba(217, 164, 75, 0.45); }
  70% { box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45), 0 0 0 14px rgba(217, 164, 75, 0); }
  100% { box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45), 0 0 0 0 rgba(217, 164, 75, 0); }
}

@keyframes bot-eyes-blink {
  0%, 92%, 100% { transform: scaleY(1); }
  95% { transform: scaleY(0.1); }
}

@keyframes bot-blink-light {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.35; }
}

@keyframes bot-bubble-in {
  from { opacity: 0; transform: translateY(6px) scale(0.96); }
  to { opacity: 1; transform: translateY(0) scale(1); }
}

@keyframes bot-panel-in {
  from { opacity: 0; transform: translateY(8px); }
  to { opacity: 1; transform: translateY(0); }
}

/* Anyone who asked their system for less motion gets a still robot: the
   animations are decorative, never the only way to understand the UI. */
@media (prefers-reduced-motion: reduce) {
  .bot-fab,
  .bot-antenna,
  .bot-eyes,
  .bot-bubble,
  .bot-panel {
    animation: none;
  }

  .bot-fab:hover {
    transform: none;
  }
}

/* Small screens: keep the robot out of the way of the content edges. */
@media (max-width: 600px) {
  .bot {
    right: 0.9rem;
    bottom: 0.9rem;
  }

  /* Above the chat composer, which is ~7rem tall on a phone. */
  .bot.room {
    bottom: 8.5rem;
  }

  .bot-fab {
    width: 56px;
    height: 56px;
  }
}
</style>
