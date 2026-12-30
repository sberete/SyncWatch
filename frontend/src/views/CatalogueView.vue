<script setup>
// The hand-written catalogue: 63 public-domain classics with a French title
// and a one-line pitch, in a single page with its own filter. No API call:
// the list ships with the app.
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { CATALOGUE, catalogueItem } from '../data/catalogue'

const { t } = useI18n()

const search = ref('')

// Filters on the French title, the pitch and the year, so "1963" or "Keaton"
// both work. Accents are folded: "haxan" finds "Häxan".
function fold(value) {
  return value
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
}

const filtered = computed(() => {
  const needle = fold(search.value.trim())
  if (!needle) return CATALOGUE
  return CATALOGUE.filter((film) =>
    fold(`${film.title} ${film.pitch} ${film.year}`).includes(needle)
  )
})
</script>

<template>
  <main class="catalogue">
    <header class="catalogue-head">
      <h1>{{ t('catalogue.title') }}</h1>
      <p class="muted">{{ t('catalogue.subtitle') }}</p>
      <div class="catalogue-tools">
        <input
          v-model="search"
          class="input"
          type="search"
          :placeholder="t('catalogue.search')"
          :aria-label="t('catalogue.search')"
        />
        <span class="muted count">{{ t('catalogue.count', { n: filtered.length }) }}</span>
      </div>
    </header>

    <p v-if="!filtered.length" class="muted">{{ t('catalogue.empty') }}</p>

    <ul class="catalogue-grid">
      <li v-for="film in filtered" :key="film.id">
        <router-link :to="`/watch/${film.provider}/${encodeURIComponent(film.id)}`" class="catalogue-card">
          <!-- The archive's own image is often a title card rather than a
               poster: used as a dark backdrop with the title set over it, it
               reads as a programme card instead of a broken picture. -->
          <span class="catalogue-poster">
            <img
              class="catalogue-image"
              :src="catalogueItem(film).thumbnail"
              alt=""
              loading="lazy"
              decoding="async"
            />
            <span class="catalogue-title">{{ film.title }}</span>
            <span v-if="film.year" class="catalogue-year">{{ film.year }}</span>
          </span>
          <span class="catalogue-pitch">{{ film.pitch }}</span>
        </router-link>
      </li>
    </ul>
  </main>
</template>

<style scoped>
.catalogue {
  /* Same top offset as every other page: the header is fixed. */
  width: 100%;
  max-width: 1280px;
  margin: 0 auto;
  padding: calc(var(--header-h) + 2rem) var(--gutter) 4rem;
}

.catalogue-head h1 {
  margin: 0 0 0.3rem;
}

.catalogue-tools {
  display: flex;
  align-items: center;
  gap: 1rem;
  margin: 1.5rem 0 2rem;
}

.catalogue-tools .input {
  max-width: 340px;
}

.count {
  font-size: 0.85rem;
  white-space: nowrap;
}

.catalogue-grid {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  gap: 1.6rem 1.2rem;
}

.catalogue-card {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
  color: inherit;
}

.catalogue-card:hover {
  text-decoration: none;
}

.catalogue-poster {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 0.2rem;
  aspect-ratio: 2 / 3;
  padding: 0.8rem;
  border-radius: 2px;
  border: 1px solid var(--border);
  background-color: var(--bg-elevated);
  overflow: hidden;
  transition: border-color 0.2s;
}

/* Darkens whatever the source gives us, so the title always reads. */
.catalogue-poster::before {
  content: '';
  position: absolute;
  inset: 0;
  background: linear-gradient(to top, rgba(10, 8, 6, 0.94) 0%, rgba(10, 8, 6, 0.55) 42%, rgba(10, 8, 6, 0.25) 100%);
}

.catalogue-image {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.catalogue-card:hover .catalogue-poster {
  border-color: var(--accent);
}

.catalogue-title,
.catalogue-year {
  position: relative;
}

.catalogue-title {
  color: var(--text-h);
  font-family: var(--serif);
  font-size: 1.05rem;
  line-height: 1.2;
}

.catalogue-year {
  font-size: 0.75rem;
  letter-spacing: 0.1em;
  color: var(--accent);
}

.catalogue-pitch {
  font-size: 0.82rem;
  line-height: 1.45;
  color: var(--text);
}
</style>
