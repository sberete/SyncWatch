<script setup>
// "Forgot my password": asks the backend for a one-hour reset link. The
// answer is the same whether or not the address has an account, so this
// page can never be used to find out who has one.
import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import AuthCard from '../components/AuthCard.vue'
import { forgotPassword } from '../services/api'

const { t } = useI18n()

const email = ref('')
const submitting = ref(false)
const sent = ref(false)
const error = ref('')

// Sends the request and swaps the form for the confirmation message.
async function handleSubmit() {
  error.value = ''
  submitting.value = true
  try {
    await forgotPassword(email.value)
    sent.value = true
  } catch (err) {
    error.value = err.message
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <AuthCard :title="t('auth.forgot.title')" :subtitle="t('auth.forgot.subtitle')">
    <p v-if="sent" class="muted">{{ t('auth.forgot.sent') }}</p>
    <form v-else @submit.prevent="handleSubmit">
      <label class="field">
        {{ t('auth.forgot.email') }}
        <input v-model="email" class="input" type="email" autocomplete="email" required />
      </label>
      <p v-if="error" class="msg-error">{{ error }}</p>
      <button type="submit" class="btn btn-primary btn-lg" :disabled="submitting">
        {{ submitting ? t('auth.forgot.submitting') : t('auth.forgot.submit') }}
      </button>
    </form>
    <p class="switch muted"><router-link to="/login">{{ t('auth.forgot.back') }}</router-link></p>
  </AuthCard>
</template>
