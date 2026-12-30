<script setup>
// Profile page: username editing and avatar upload/delete with a live
// progress bar.
import { ref, onMounted } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import { BASE_URL, changePassword, deleteAccount, deleteAvatar, getMe, updateMe, uploadAvatar } from '../services/api'
import { useAuth } from '../services/auth'
import { useCurrentUser } from '../services/currentUser'
import { avatarSrc } from '../services/format'

const { t } = useI18n()
const router = useRouter()
const { token, setToken, clearToken } = useAuth()
const { setUser } = useCurrentUser()

const profile = ref(null)
const username = ref('')
const error = ref('')
const success = ref('')
const uploading = ref(false)
const uploadProgress = ref(0)
const deletingAvatar = ref(false)

// --- Password change ---
const currentPassword = ref('')
const newPassword = ref('')
const confirmPassword = ref('')
const changingPassword = ref(false)
const passwordError = ref('')
const passwordSuccess = ref('')

// --- Account deletion ---
const confirmingDelete = ref(false)
const deletingAccount = ref(false)
const deleteError = ref('')

onMounted(loadProfile)

// Loads the logged-in user's own profile.
async function loadProfile() {
  try {
    profile.value = await getMe(token.value)
    username.value = profile.value.username
  } catch {
    clearToken()
    router.push('/login')
  }
}

// Updates the local profile and the shared header state (avatar, username in the menu).
function applyProfile(value) {
  profile.value = value
  setUser(value)
}

// Saves a new username.
async function handleUpdateUsername() {
  error.value = ''
  success.value = ''
  try {
    applyProfile(await updateMe(token.value, username.value))
    success.value = t('profile.successProfile')
  } catch (err) {
    error.value = err.message
  }
}

// Changes the password: proves the current one, sets the new one, and
// keeps this browser signed in with the session the backend hands back.
async function handleChangePassword() {
  passwordError.value = ''
  passwordSuccess.value = ''

  if (newPassword.value !== confirmPassword.value) {
    passwordError.value = t('profile.password.mismatch')
    return
  }

  changingPassword.value = true
  try {
    const answer = await changePassword(token.value, currentPassword.value, newPassword.value)
    setToken(answer.token)
    currentPassword.value = ''
    newPassword.value = ''
    confirmPassword.value = ''
    passwordSuccess.value = t('profile.password.changed')
  } catch (err) {
    // The backend answers "unauthorized" for a wrong current password.
    passwordError.value = err.message === 'unauthorized'
      ? t('profile.password.wrong')
      : err.message === 'this account signs in with Google or GitHub'
        ? t('profile.password.oauthOnly')
        : err.message
  } finally {
    changingPassword.value = false
  }
}

// Deletes the account for good, then sends the browser back home.
async function handleDeleteAccount() {
  deleteError.value = ''
  deletingAccount.value = true
  try {
    await deleteAccount(token.value)
    clearToken()
    router.push('/')
  } catch (err) {
    deleteError.value = err.message
    deletingAccount.value = false
  }
}

// Uploads a newly selected avatar file, tracking progress.
async function handleAvatarChange(event) {
  const file = event.target.files[0]
  // Clear the value right away: otherwise re-picking the SAME file after
  // an error wouldn't re-trigger @change (the browser sees no value change).
  event.target.value = ''
  if (!file) return

  error.value = ''
  success.value = ''
  uploading.value = true
  uploadProgress.value = 0
  try {
    applyProfile(await uploadAvatar(token.value, file, (percent) => {
      uploadProgress.value = percent
    }))
    success.value = t('profile.successAvatar')
  } catch (err) {
    error.value = err.message
  } finally {
    uploading.value = false
  }
}

// Removes the current avatar.
async function handleAvatarDelete() {
  error.value = ''
  success.value = ''
  deletingAvatar.value = true
  try {
    applyProfile(await deleteAvatar(token.value))
    success.value = t('profile.successAvatarDeleted')
  } catch (err) {
    error.value = err.message
  } finally {
    deletingAvatar.value = false
  }
}
</script>

<template>
  <main class="page">
    <div class="container">
      <h1>{{ t('profile.title') }}</h1>

      <div v-if="profile" class="panel profile">
        <div class="avatar-col">
          <img :src="avatarSrc(BASE_URL, profile.avatar_url)" alt="Avatar" class="avatar" />
          <div v-if="uploading" class="upload-progress">
            <div class="upload-progress-track">
              <div class="upload-progress-bar" :style="{ width: `${uploadProgress}%` }"></div>
            </div>
            <span class="upload-progress-label">{{ uploadProgress }}%</span>
          </div>
          <div class="avatar-actions">
            <label class="btn btn-ghost btn-sm" :class="{ 'btn-disabled': uploading }">
              {{ t('profile.changeAvatar') }}
              <input
                type="file"
                accept="image/png,image/jpeg,image/webp"
                hidden
                :disabled="uploading"
                @change="handleAvatarChange"
              />
            </label>
            <button
              v-if="profile.avatar_url"
              type="button"
              class="btn btn-ghost btn-sm"
              :disabled="deletingAvatar"
              @click="handleAvatarDelete"
            >
              {{ deletingAvatar ? t('profile.deleting') : t('profile.delete') }}
            </button>
          </div>
        </div>

        <form class="fields" @submit.prevent="handleUpdateUsername">
          <label class="field">
            {{ t('profile.username') }}
            <input v-model="username" class="input" type="text" maxlength="32" required />
          </label>
          <label class="field">
            {{ t('profile.email') }}
            <input :value="profile.email" class="input" type="email" disabled />
          </label>
          <p v-if="error" class="msg-error">{{ error }}</p>
          <p v-if="success" class="msg-success">{{ success }}</p>
          <button type="submit" class="btn btn-primary">{{ t('profile.save') }}</button>
        </form>
      </div>

      <div v-else class="panel skeleton" style="height: 240px"></div>

      <section v-if="profile" class="panel block">
        <h2>{{ t('profile.password.title') }}</h2>
        <p class="muted">{{ t('profile.password.hint') }}</p>
        <form class="fields" @submit.prevent="handleChangePassword">
          <label class="field">
            {{ t('profile.password.current') }}
            <input v-model="currentPassword" class="input" type="password" autocomplete="current-password" required />
          </label>
          <label class="field">
            {{ t('profile.password.new') }}
            <input v-model="newPassword" class="input" type="password" autocomplete="new-password" minlength="8" required />
          </label>
          <label class="field">
            {{ t('profile.password.confirm') }}
            <input v-model="confirmPassword" class="input" type="password" autocomplete="new-password" minlength="8" required />
          </label>
          <p v-if="passwordError" class="msg-error">{{ passwordError }}</p>
          <p v-if="passwordSuccess" class="msg-success">{{ passwordSuccess }}</p>
          <button type="submit" class="btn btn-primary" :disabled="changingPassword">
            {{ changingPassword ? t('profile.password.saving') : t('profile.password.submit') }}
          </button>
        </form>
      </section>

      <section v-if="profile" class="panel block danger">
        <h2>{{ t('profile.danger.title') }}</h2>
        <p class="muted">{{ t('profile.danger.hint') }}</p>
        <div v-if="!confirmingDelete">
          <button type="button" class="btn btn-danger" @click="confirmingDelete = true">
            {{ t('profile.danger.delete') }}
          </button>
        </div>
        <div v-else class="confirm">
          <p>{{ t('profile.danger.warning') }}</p>
          <p v-if="deleteError" class="msg-error">{{ deleteError }}</p>
          <div class="confirm-actions">
            <button type="button" class="btn btn-danger" :disabled="deletingAccount" @click="handleDeleteAccount">
              {{ deletingAccount ? t('profile.danger.deleting') : t('profile.danger.confirmDelete') }}
            </button>
            <button type="button" class="btn btn-ghost" :disabled="deletingAccount" @click="confirmingDelete = false">
              {{ t('profile.danger.cancel') }}
            </button>
          </div>
        </div>
      </section>
    </div>
  </main>
</template>

<style scoped>
.container {
  max-width: 720px;
  margin: 0 auto;
}

.profile {
  display: flex;
  flex-wrap: wrap;
  gap: 2rem;
  margin-top: 1.5rem;
}

.avatar-col {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 0.75rem;
}

.avatar {
  width: 120px;
  height: 120px;
  border-radius: 50%;
  object-fit: cover;
  background: var(--bg-hover);
  border: 3px solid var(--border);
}

.upload-progress {
  display: flex;
  align-items: center;
  gap: 0.5rem;
  width: 120px;
}

.upload-progress-track {
  flex: 1;
  height: 0.4rem;
  border-radius: 999px;
  background: var(--bg-hover);
  overflow: hidden;
}

.upload-progress-bar {
  height: 100%;
  background: var(--accent);
  transition: width 0.15s ease;
}

.upload-progress-label {
  min-width: 2.5em;
  text-align: right;
  font-size: 0.75rem;
  color: var(--text);
}

.avatar-actions {
  display: flex;
  gap: 0.5rem;
}

.avatar-actions .btn-disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.fields {
  flex: 1;
  min-width: 240px;
  display: flex;
  flex-direction: column;
  gap: 1rem;
}

.fields .btn {
  align-self: flex-start;
}

/* Password and account deletion: same panel rhythm as the profile block. */
.block {
  margin-top: 1.5rem;
  display: flex;
  flex-direction: column;
  gap: 0.9rem;
}

.block h2 {
  font-size: 1.15rem;
}

.danger {
  border-color: rgba(224, 108, 90, 0.35);
}

.confirm {
  display: flex;
  flex-direction: column;
  gap: 0.8rem;
}

.confirm-actions {
  display: flex;
  gap: 0.6rem;
  flex-wrap: wrap;
}
</style>
