<script setup>
// "CinéBot" card on the home page: one person says what they feel like,
// the backend answers with three films that really exist in the catalogue,
// each with a one-line reason. The model only picks among real entries,
// so every card links to something the site can actually play.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { askBot } from '../services/api'
import { useAuth } from '../services/auth'
import { PROVIDER_LABELS } from '../services/format'

const { t, locale } = useI18n()
const { token } = useAuth()

const wishes = ref('')
const picks = ref([])
const loading = ref(false)
const error = ref('')

// Sends the wishes and shows the answer.
async function ask() {
  const text = wishes.value.trim()
  if (!text || loading.value) return

  loading.value = true
  error.value = ''
  picks.value = []
  try {
    const answer = await askBot(token.value, text, locale.value)
    picks.value = answer.picks
  } catch (err) {
    error.value = explain(err)
  } finally {
    loading.value = false
  }
}

// The backend answers with a short code ("bot_not_configured"...), so the
// sentence itself stays in the user's language.
function explain(err) {
  const keys = {
    bot_not_configured: 'bot.disabled',
    bot_rate_limited: 'bot.rateLimited',
    bot_no_match: 'bot.noMatch',
  }
  return keys[err.message] ? t(keys[err.message]) : t('bot.error')
}
</script>

<template>
  <section class="bot">
    <div class="bot-head">
      <h2>🎬 {{ t('bot.title') }}</h2>
      <p class="muted">{{ t('bot.subtitle') }}</p>
    </div>

    <form class="bot-form" @submit.prevent="ask">
      <input
        v-model="wishes"
        class="input"
        type="text"
        maxlength="300"
        :placeholder="t('bot.placeholder')"
        :disabled="loading"
      />
      <button type="submit" class="btn btn-primary" :disabled="loading || !wishes.trim()">
        {{ loading ? t('bot.thinking') : t('bot.ask') }}
      </button>
    </form>

    <p v-if="error" class="msg-error">{{ error }}</p>

    <ul v-if="picks.length" class="bot-picks">
      <li v-for="pick in picks" :key="`${pick.provider}:${pick.id}`">
        <router-link :to="`/watch/${pick.provider}/${encodeURIComponent(pick.id)}`" class="bot-pick">
          <img v-if="pick.thumbnail" :src="pick.thumbnail" alt="" />
          <span v-else class="bot-pick-placeholder" aria-hidden="true">🎞️</span>
          <span class="bot-pick-body">
            <span class="bot-pick-title">
              {{ pick.title }}<template v-if="pick.year"> ({{ pick.year }})</template>
            </span>
            <span class="bot-pick-why">{{ pick.why }}</span>
            <span class="muted bot-pick-source">{{ PROVIDER_LABELS[pick.provider] }}</span>
          </span>
        </router-link>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.bot {
  margin: 0 var(--gutter) 2.5rem;
  padding: 1.25rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: rgba(21, 21, 29, 0.6);
  display: flex;
  flex-direction: column;
  gap: 0.9rem;
}

.bot-head h2 {
  font-size: 1.15rem;
}

.bot-head p {
  margin-top: 0.25rem;
  font-size: 0.9rem;
}

.bot-form {
  display: flex;
  gap: 0.6rem;
}

.bot-form .input {
  flex: 1;
}

.bot-picks {
  list-style: none;
  padding: 0;
  margin: 0;
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: 0.75rem;
}

.bot-pick {
  display: flex;
  gap: 0.75rem;
  padding: 0.6rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  color: var(--text);
  text-decoration: none;
  height: 100%;
}

.bot-pick:hover {
  background: var(--bg-hover);
}

.bot-pick img,
.bot-pick-placeholder {
  width: 64px;
  height: 96px;
  object-fit: cover;
  border-radius: 6px;
  flex-shrink: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: var(--bg-hover);
  font-size: 1.5rem;
}

.bot-pick-body {
  display: flex;
  flex-direction: column;
  gap: 0.2rem;
  min-width: 0;
}

.bot-pick-title {
  color: var(--text-h);
  font-weight: 600;
  font-size: 0.95rem;
}

.bot-pick-why {
  font-size: 0.85rem;
  line-height: 1.4;
}

.bot-pick-source {
  font-size: 0.75rem;
  margin-top: auto;
}
</style>
