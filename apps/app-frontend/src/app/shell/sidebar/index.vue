<script setup lang="ts">
import { LogInIcon } from '@modrinth/assets'
import { Button, defineMessages, useScrollIndicator, useVIntl } from '@modrinth/ui'
import { OverlayScrollbars } from 'overlayscrollbars'
import { computed, onMounted, onScopeDispose, ref, watch } from 'vue'
import { useRoute } from 'vue-router'

import { useAppSettings } from '@/composables/use-app-settings'
import { useTheme } from '@/composables/use-theme'
import PrideFundraiserBanner from '@/features/campaigns/pride-fundraiser-banner.vue'
import FriendsList from '@/features/friends/friends-list/index.vue'
import AccountsCard from '@/features/minecraft-accounts/accounts-card.vue'
import type { MinecraftAccountsActions } from '@/features/minecraft-accounts/context'
import NewsSidebar from '@/features/news/news-sidebar.vue'
import OnboardingChecklist from '@/features/onboarding/checklist.vue'
import type { ModrinthCredentials } from '@/helpers/mr_auth'
import { SIDEBAR_MOTION_MS } from '@/helpers/noctrinth-sidebar-motion'
import { injectOnboardingChecklist } from '@/providers/onboarding-checklist'

import Promotion from './promotion.vue'

const props = defineProps<{
	credentials: ModrinthCredentials | null | undefined
	hasPlus: boolean
	showAd: boolean
	visible: boolean
	requestSignIn: () => void
}>()

/**
 * Noctrinth: the default content stays up until the column has finished
 * closing (App.vue's `.app-contents` transition), so what slides away is the
 * sidebar and not an empty panel.
 */
const contentVisible = ref(props.visible)
let hideContentTimer: ReturnType<typeof setTimeout> | undefined
watch(
	() => props.visible,
	(visible) => {
		clearTimeout(hideContentTimer)
		if (visible) contentVisible.value = true
		else hideContentTimer = setTimeout(() => (contentVisible.value = false), SIDEBAR_MOTION_MS)
	},
)
onScopeDispose(() => clearTimeout(hideContentTimer))

const emit = defineEmits<{
	'create-instance': []
	'login-modrinth': []
	/** Noctrinth: adding a Minecraft account asks which kind first. */
	'add-minecraft-account': []
}>()

const { formatMessage } = useVIntl()
const appTheme = useTheme()
const appSettings = useAppSettings()
const route = useRoute()
const showDefaultContent = computed(
	() =>
		contentVisible.value &&
		!route.matched.some(
			({ name }) =>
				name === 'Discover content' ||
				name === 'Collection' ||
				name === 'Organization' ||
				name === 'User' ||
				name === 'Project',
		),
)
const { hasLoggedIntoMinecraft, hasLoggedIntoModrinth, showChecklist } = injectOnboardingChecklist()
const checklistVisible = computed(() => appSettings.showGettingStarted && showChecklist.value)
const showFriendsList = computed(() => !checklistVisible.value || hasLoggedIntoModrinth.value)
const accounts = ref<InstanceType<typeof AccountsCard> | null>(null)
const friends = ref<InstanceType<typeof FriendsList> | null>(null)
const scrollContainer = ref<HTMLElement | null>(null)
const scrollViewport = ref<HTMLElement | null>(null)
const upgradeHeight = ref(0)
const promotionPaddingStyle = computed(() =>
	props.showAd ? { paddingBottom: `calc(1rem + ${upgradeHeight.value}px)` } : undefined,
)
const promotionFadeStyle = computed(() =>
	props.showAd ? { height: `calc(2rem + ${upgradeHeight.value}px)` } : undefined,
)
const { showTopFade, showBottomFade, checkScrollState } = useScrollIndicator(scrollViewport)

let removeScrollbarListener: (() => void) | undefined

onMounted(() => {
	if (!scrollContainer.value) return
	const scrollbars = OverlayScrollbars(scrollContainer.value)
	if (!scrollbars) return
	scrollViewport.value = scrollbars.elements().viewport
	removeScrollbarListener = scrollbars.on('updated', checkScrollState)
})

onScopeDispose(() => removeScrollbarListener?.())

const minecraftAccounts = computed<MinecraftAccountsActions | null>(() => {
	const card = accounts.value
	if (!card) return null
	return {
		loginDisabled: card.loginDisabled,
		refreshValues: card.refreshValues,
		setEquippedSkin: card.setEquippedSkin,
		setLoginDisabled: card.setLoginDisabled,
		login: card.login,
		selectedAccount: card.selectedAccount,
		showElyLogin: card.showElyLogin,
	}
})

function showAddFriendModal() {
	friends.value?.showAddFriendModal()
}

defineExpose({ minecraftAccounts, showAddFriendModal })

const scrollbarOptions = Object.freeze({
	overflow: {
		x: 'hidden',
		y: 'scroll',
	},
})

const messages = defineMessages({
	signIn: {
		id: 'minecraft-account.sign-in',
		defaultMessage: 'Sign in to Minecraft',
	},
	playingAs: {
		id: 'app.sidebar.playing-as',
		defaultMessage: 'Playing as',
	},
})
</script>

<template>
	<div
		class="app-sidebar mt-px relative flex h-[calc(100vh-var(--top-bar-height))] w-[--right-bar-width] shrink-0 flex-col overflow-visible border-0 border-l border-[--brand-gradient-border] before:pointer-events-none before:absolute before:inset-y-0 before:-left-8 before:w-8 before:content-['']"
		:class="{
			'before:shadow-[-15px_0_15px_-15px_rgba(0,0,0,0.1)_inset]': appTheme.advancedRendering,
		}"
	>
		<div class="relative flex min-h-0 grow shrink flex-col">
			<div
				ref="scrollContainer"
				v-overlay-scrollbars="scrollbarOptions"
				class="app-sidebar-scrollable relative min-h-0 grow shrink"
				data-overlayscrollbars-initialize
			>
				<OnboardingChecklist
					v-if="appSettings.showGettingStarted"
					@dismiss="appSettings.showGettingStarted = false"
					@create-instance="emit('create-instance')"
					@login-minecraft="emit('add-minecraft-account')"
					@login-modrinth="emit('login-modrinth')"
				/>
				<div id="sidebar-teleport-target" class="sidebar-teleport-content contents"></div>
				<div
					class="sidebar-default-content hidden flex-col pb-2 pt-1"
					:class="{ 'sidebar-enabled': showDefaultContent }"
				>
					<section
						v-if="
							accounts && !accounts.hasAccounts && (!checklistVisible || hasLoggedIntoMinecraft)
						"
						class="px-4 py-2"
					>
						<Button
							type="colored"
							color="brand"
							class="w-full"
							:disabled="accounts.loginDisabled"
							@click="emit('add-minecraft-account')"
						>
							<LogInIcon />
							{{ formatMessage(messages.signIn) }}
						</Button>
					</section>
					<div
						v-if="
							accounts && !accounts.hasAccounts && (!checklistVisible || hasLoggedIntoMinecraft)
						"
						class="sidebar-divider"
						aria-hidden="true"
					/>
					<section
						v-show="accounts?.hasAccounts"
						data-guide="minecraft-account"
						class="px-4 py-2"
					>
						<div class="mb-2 flex h-6 items-center">
							<h3 class="m-0 min-w-0 truncate text-base font-semibold text-contrast">
								{{ formatMessage(messages.playingAs) }}
							</h3>
						</div>
						<Suspense>
							<AccountsCard ref="accounts" @add-account="emit('add-minecraft-account')" />
						</Suspense>
					</section>
					<div v-show="accounts?.hasAccounts" class="sidebar-divider" aria-hidden="true" />
					<section v-show="showFriendsList" class="px-4 py-2">
						<Suspense>
							<FriendsList
								ref="friends"
								:credentials="credentials ?? null"
								:sign-in="requestSignIn"
							/>
						</Suspense>
					</section>
					<div v-show="showFriendsList" class="sidebar-divider" aria-hidden="true" />
					<PrideFundraiserBanner
						class="px-4 py-2 after:mt-4 after:block after:border-0 after:border-t after:border-solid after:border-surface-5 after:content-['']"
					/>
					<NewsSidebar v-if="appSettings.showSidebarNews" :style="promotionPaddingStyle" />
				</div>
			</div>
			<div
				class="sidebar-scroll-fade pointer-events-none absolute inset-x-0 top-0 z-10 h-8 rotate-180 transition-opacity duration-200 motion-reduce:transition-none"
				:class="showTopFade ? 'opacity-100' : 'opacity-0'"
				aria-hidden="true"
			/>
			<div
				class="sidebar-scroll-fade pointer-events-none absolute inset-x-0 bottom-0 z-10 h-8 transition-opacity duration-200 motion-reduce:transition-none"
				:class="showAd || showBottomFade ? 'opacity-100' : 'opacity-0'"
				:style="promotionFadeStyle"
				aria-hidden="true"
			/>
		</div>
		<Promotion v-if="showAd" @upgrade-height="upgradeHeight = $event" />
	</div>
</template>

<style scoped>
.app-sidebar {
	background: var(--brand-gradient-bg);
	--color-button-bg: var(--brand-gradient-button);
	--surface-4: var(--brand-gradient-button);
	--color-button-bg-hover: var(--brand-gradient-border);
	--surface-5: var(--brand-gradient-border);
	--color-divider: var(--brand-gradient-border);
	--color-divider-dark: var(--brand-gradient-border);
}

.sidebar-teleport-content:empty + .sidebar-default-content.sidebar-enabled {
	display: flex;
}

.sidebar-divider {
	margin: 0.5rem 1rem;
	border-top: 1px solid var(--surface-5);
}

.sidebar-scroll-fade {
	background: var(--brand-gradient-fade-out-color);
}
</style>
