<script setup>
// Home page: hero banner, recommendations, and themed rows when logged
// in; a marketing landing page otherwise.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import BotWidget from '../components/BotWidget.vue'
import HeroBanner from '../components/HeroBanner.vue'
import MediaRow from '../components/MediaRow.vue'
import RecommendedRow from '../components/RecommendedRow.vue'
import { useAuth } from '../services/auth'

const { t } = useI18n()
const { token } = useAuth()

// Twelve public-domain classics, one per week: the hero changes on its own,
// with no cron job and nothing stored on the server. Every identifier was
// checked against the archive's own search before being written here.
const FEATURED = [
  { provider: 'archive', id: 'Nosferatu_most_complete_version_93_mins.' },
  { provider: 'archive', id: 'metropolis-1927-english-titles' },
  { provider: 'archive', id: 'The_General_Buster_Keaton' },
  { provider: 'archive', id: 'sherlockjr1924_201909' },
  { provider: 'archive', id: 'Night.Of.The.Living.Dead_1080p' },
  { provider: 'archive', id: 'his_girl_friday' },
  { provider: 'archive', id: 'charade-1963-cary-grant-audrey-hepburn-comedy-mystery-romance-thriller-full-movie' },
  { provider: 'archive', id: 'Detour' },
  { provider: 'archive', id: 'TheStranger_0' },
  { provider: 'archive', id: 'plan.-9.-from.-outer.-space.-1957' },
  { provider: 'archive', id: 'DasKabinettdesDoktorCaligariTheCabinetofDrCaligari' },
  { provider: 'archive', id: 'CarnivalofSouls' },
]

// ISO week number (1-53): the same week gives the same film everywhere.
function isoWeek(date) {
  const d = new Date(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()))
  d.setUTCDate(d.getUTCDate() + 4 - (d.getUTCDay() || 7))
  const start = Date.UTC(d.getUTCFullYear(), 0, 1)
  return Math.ceil(((d - start) / 86400000 + 1) / 7)
}

const featured = computed(() => FEATURED[isoWeek(new Date()) % FEATURED.length])

// Each row is a search targeted at one source. `query` goes to the backend
// as-is (search terms, never translated); only `titleKey` (the displayed
// label) follows the active locale.
// Rows are either "popular" (the archive's own watch counts, optionally inside
// one decade) or a keyword search. The popular ones are what turn a catalogue
// of 30 000 films into something you can browse.
const ROWS = [
  { key: 'popular', titleKey: 'home.rows.popular', query: '', sort: 'popular', provider: 'archive' },
  { key: 'silent', titleKey: 'home.rows.silent', query: '', sort: 'popular', decade: 1920, provider: 'archive' },
  { key: 'fifties', titleKey: 'home.rows.fifties', query: '', sort: 'popular', decade: 1950, provider: 'archive' },
  { key: 'chaplin', titleKey: 'home.rows.chaplin', query: 'chaplin', provider: 'archive' },
  { key: 'keaton', titleKey: 'home.rows.keaton', query: 'keaton', provider: 'archive' },
  { key: 'animation', titleKey: 'home.rows.animation', query: 'blender', provider: 'peertube' },
  { key: 'documentaries', titleKey: 'home.rows.documentaries', query: 'documentaire', provider: 'peertube' },
]

const rows = computed(() => ROWS.map((row) => ({ ...row, title: t(row.titleKey) })))
</script>

<template>
  <main v-if="token">
    <HeroBanner :provider="featured.provider" :id="featured.id" />
    <BotWidget />
    <RecommendedRow />
    <MediaRow
      v-for="row in rows"
      :key="row.key"
      :title="row.title"
      :query="row.query"
      :provider="row.provider"
      :sort="row.sort"
      :decade="row.decade"
    />
  </main>

  <main v-else class="landing">
    <div class="landing-bg" aria-hidden="true"></div>
    <div class="landing-content">
      <h1>{{ t('home.landing.titleLine1') }}<br />{{ t('home.landing.titleLine2') }}</h1>
      <p class="lead">{{ t('home.landing.lead') }}</p>
      <div class="cta">
        <router-link to="/signup" class="btn btn-primary btn-lg">{{ t('home.landing.createAccount') }}</router-link>
        <router-link to="/login" class="btn btn-ghost btn-lg">{{ t('home.landing.haveAccount') }}</router-link>
      </div>

      <ul class="features">
        <li>
          <strong>{{ t('home.landing.features.legal.title') }}</strong>
          <span>{{ t('home.landing.features.legal.desc') }}</span>
        </li>
        <li>
          <strong>{{ t('home.landing.features.friends.title') }}</strong>
          <span>{{ t('home.landing.features.friends.desc') }}</span>
        </li>
        <li>
          <strong>{{ t('home.landing.features.hosting.title') }}</strong>
          <span>{{ t('home.landing.features.hosting.desc') }}</span>
        </li>
      </ul>
    </div>
  </main>
</template>

<style scoped>
.landing {
  position: relative;
  min-height: 100svh;
  display: flex;
  align-items: center;
  padding: calc(var(--header-h) + 2rem) var(--gutter) 3rem;
  overflow: hidden;
}

.landing-bg {
  position: absolute;
  inset: 0;
  background:
    radial-gradient(ellipse at 20% 20%, rgba(217, 164, 75, 0.13), transparent 55%),
    radial-gradient(ellipse at 85% 75%, rgba(217, 164, 75, 0.06), transparent 50%);
}

.landing-content {
  position: relative;
  max-width: 720px;
}

.landing h1 {
  font-size: clamp(2.25rem, 6vw, 4rem);
}

.lead {
  margin-top: 1.25rem;
  font-size: 1.15rem;
  max-width: 560px;
}

.cta {
  display: flex;
  flex-wrap: wrap;
  gap: 0.75rem;
  margin-top: 2rem;
}

.features {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
  gap: 1rem;
  list-style: none;
  padding: 0;
  margin: 3.5rem 0 0;
}

.features li {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  padding: 1rem;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: rgba(28, 25, 22, 0.7);
  font-size: 0.9rem;
}

.features strong {
  color: var(--text-h);
}
</style>
