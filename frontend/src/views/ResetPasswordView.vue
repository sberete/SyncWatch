<script setup>
// Landing page for a reset link (?token=...): sets the new password. Works
// signed in or out, since the link may be opened on another device.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import AuthCard from '../components/AuthCard.vue'
import { resetPassword } from '../services/api'

const { t } = useI18n()
const route = useRoute()

const password = ref('')
const confirm = ref('')
const submitting = ref(false)
const done = ref(false)
const error = ref('')

// Checks both fields match, then hands the token to the backend. An invalid
// or expired token comes back as an error the backend worded.
async function handleSubmit() {
  error.value = ''
  if (password.value !== confirm.value) {
    error.value = t('auth.reset.mismatch')
    return
  }
  submitting.value = true
  try {
    await resetPassword(String(route.query.token || ''), password.value)
    done.value = true
  } catch (err) {
    error.value = err.message
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <AuthCard :title="t('auth.reset.title')" :subtitle="t('auth.reset.subtitle')">
    <p v-if="done" class="muted">{{ t('auth.reset.done') }}</p>
    <form v-else @submit.prevent="handleSubmit">
      <label class="field">
        {{ t('auth.reset.password') }}
        <input v-model="password" class="input" type="password" autocomplete="new-password" minlength="8" required />
      </label>
      <label class="field">
        {{ t('auth.reset.confirm') }}
        <input v-model="confirm" class="input" type="password" autocomplete="new-password" minlength="8" required />
      </label>
      <p v-if="error" class="msg-error">{{ error }}</p>
      <button type="submit" class="btn btn-primary btn-lg" :disabled="submitting">
        {{ submitting ? t('auth.reset.submitting') : t('auth.reset.submit') }}
      </button>
    </form>
    <p class="switch muted"><router-link to="/login">{{ t('auth.reset.login') }}</router-link></p>
  </AuthCard>
</template>
