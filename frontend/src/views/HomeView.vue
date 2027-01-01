<script setup>
// Home page: hero banner, recommendations, and themed rows when logged
// in; a marketing landing page otherwise.
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import BotWidget from '../components/BotWidget.vue'
import HeroBanner from '../components/HeroBanner.vue'
import MediaRow from '../components/MediaRow.vue'
import { CATALOGUE, catalogueItem } from '../data/catalogue'
import RecommendedRow from '../components/RecommendedRow.vue'
import { useAuth } from '../services/auth'

const { t } = useI18n()
const { token } = useAuth()

// Twelve public-domain classics, one per week: the hero changes on its own,
// with no cron job and nothing stored on the server. Every identifier was
// checked against the archive's own search before being written here.
const FEATURED = [
  { provider: 'archive', id: 'Nosferatu_most_complete_version_93_mins.', title: 'Nosferatu', year: 1922,
    tagline: "Le vampire de Murnau : une ombre entre par la fenêtre." },
  { provider: 'archive', id: 'metropolis-1927-english-titles', title: 'Metropolis', year: 1927,
    tagline: 'La ville-machine de Fritz Lang, entre gratte-ciel et catacombes.' },
  { provider: 'archive', id: 'The_General_Buster_Keaton', title: 'The General', year: 1926,
    tagline: 'Keaton et sa locomotive : la poursuite la plus drôle du muet.' },
  { provider: 'archive', id: 'sherlockjr1924_201909', title: 'Sherlock Jr.', year: 1924,
    tagline: "Un projectionniste entre dans l'écran et devient le héros." },
  { provider: 'archive', id: 'Night.Of.The.Living.Dead_1080p', title: 'La Nuit des morts-vivants', year: 1968,
    tagline: 'Le film qui a inventé les zombies modernes.' },
  { provider: 'archive', id: 'his_girl_friday', title: 'His Girl Friday', year: 1940,
    tagline: 'Le journalisme à la vitesse de la réplique.' },
  { provider: 'archive', id: 'charade-1963-cary-grant-audrey-hepburn-comedy-mystery-romance-thriller-full-movie',
    title: 'Charade', year: 1963,
    tagline: 'Cary Grant et Audrey Hepburn, à Paris, entre deux mensonges.' },
  { provider: 'archive', id: 'Detour', title: 'Détour', year: 1945,
    tagline: 'Le film noir le plus sec jamais tourné en dix jours.' },
  { provider: 'archive', id: 'TheStranger_0', title: "L'Étranger", year: 1946,
    tagline: 'Welles traque un nazi caché dans une petite ville.' },
  { provider: 'archive', id: 'plan.-9.-from.-outer.-space.-1957', title: 'Plan 9 from Outer Space', year: 1959,
    tagline: "Le nanar culte d'Ed Wood, à voir au second degré." },
  { provider: 'archive', id: 'DasKabinettdesDoktorCaligariTheCabinetofDrCaligari',
    title: 'Le Cabinet du docteur Caligari', year: 1920,
    tagline: "Le décor peint qui a inventé le cinéma expressionniste." },
  { provider: 'archive', id: 'CarnivalofSouls', title: 'Carnival of Souls', year: 1962,
    tagline: 'Une organiste poursuivie par des silhouettes blanches.' },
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
// The hand-written catalogue comes first: it is the only row a person chose.
const CATALOGUE_ROW = {
  key: 'catalogue',
  titleKey: 'home.rows.catalogue',
  local: CATALOGUE.slice(0, 12).map(catalogueItem),
  seeAllTo: '/catalogue',
}

const ROWS = [
  { key: 'popular', titleKey: 'home.rows.popular', query: '', sort: 'popular', provider: 'archive' },
  { key: 'silent', titleKey: 'home.rows.silent', query: '', sort: 'popular', decade: 1920, provider: 'archive' },
  { key: 'fifties', titleKey: 'home.rows.fifties', query: '', sort: 'popular', decade: 1950, provider: 'archive' },
  { key: 'chaplin', titleKey: 'home.rows.chaplin', query: 'chaplin', provider: 'archive' },
  { key: 'keaton', titleKey: 'home.rows.keaton', query: 'keaton', provider: 'archive' },
  { key: 'animation', titleKey: 'home.rows.animation', query: 'blender', provider: 'peertube' },
  { key: 'documentaries', titleKey: 'home.rows.documentaries', query: 'documentaire', provider: 'peertube' },
]

const rows = computed(() => [CATALOGUE_ROW, ...ROWS].map((row) => ({ ...row, title: t(row.titleKey) })))
</script>

<template>
  <!-- Same page for everyone: the catalogue is the point of the site and
       must be browsable without an account. Only the parts that need a
       profile (recommendations, watch history) stay behind a sign-in. -->
  <main>
    <HeroBanner
      :provider="featured.provider"
      :id="featured.id"
      :title="featured.title"
      :year="featured.year"
      :tagline="featured.tagline"
    />
    <BotWidget />
    <RecommendedRow v-if="token" />
    <MediaRow
      v-for="row in rows"
      :key="row.key"
      :title="row.title"
      :query="row.query"
      :provider="row.provider"
      :sort="row.sort"
      :decade="row.decade"
      :items="row.local"
      :see-all-to="row.seeAllTo"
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
