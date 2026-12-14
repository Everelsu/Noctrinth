<script setup lang="ts">
import {
	CheckIcon,
	EditIcon,
	ExternalIcon,
	EyeIcon,
	InfoIcon,
	RotateCounterClockwiseIcon,
	ShirtIcon,
	SpinnerIcon,
	UpdatedIcon,
	WindowsIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	commonMessages,
	ConfirmModal,
	defineMessages,
	IconButton,
	injectAuth,
	injectModrinthClient,
	injectNotificationManager,
	SkinPreviewRenderer,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { arrayBufferToBase64 } from '@modrinth/utils'
import { useQuery } from '@tanstack/vue-query'
import { listen } from '@tauri-apps/api/event'
import { computedAsync, useStorage } from '@vueuse/core'
import { computed, onMounted, onUnmounted, ref, useTemplateRef, watch } from 'vue'

import EarsModIcon from '@/assets/skins/ears-mod.png'
import EditSkinModal from '@/components/ui/skin/EditSkinModal.vue'
import NoctrinthElySkinModal from '@/components/ui/skin/NoctrinthElySkinModal.vue'
import VirtualSkinSectionList from '@/components/ui/skin/VirtualSkinSectionList.vue'
import { useAppSettings } from '@/composables/use-app-settings.ts'
import { handleSevereError } from '@/composables/use-error.js'
import { injectMinecraftAccounts } from '@/features/minecraft-accounts/context'
import {
	isYggdrasilAccount,
	useYggdrasilTextures,
} from '@/features/minecraft-accounts/use-yggdrasil-textures'
import { deleteLegacySkinPreviewStorage } from '@/features/skins/legacy-preview-storage'
import { check_reachable, get_default_user, login as login_flow, users } from '@/helpers/auth'
import { ely_open_skin_window } from '@/helpers/ely_auth'
import {
	clearElySkinCache,
	editElySkin,
	ELY_FALLBACK_SKIN,
	type ElyUploadedSkin,
	getElyCapeTexture,
	getElyCatalogueTexture,
	getElyCurrentSkinUrl,
	getElySkinTexture,
	listElySkins,
	removeElySkin,
	uploadElySkin,
	wearElySkin,
} from '@/helpers/ely_skins'
import { listenNativeDragDrop, type NativeDragDropEvent } from '@/helpers/native-drag-drop'
import { offline_player_cape, type PlayerCapeSource } from '@/helpers/offline_auth'
import type { Cape, Skin, SkinModel, SkinTextureUrl } from '@/helpers/skins.ts'
import {
	determineModelType,
	equip_skin,
	filterDefaultSkins,
	filterSavedSkins,
	flush_pending_skin_change,
	flush_pending_skin_change_for_profile,
	get_available_capes,
	get_available_skins,
	get_dragged_skin_data,
	get_normalized_skin_texture,
	normalize_skin_texture,
	remove_custom_skin,
	save_custom_skin,
	set_custom_skin_order,
} from '@/helpers/skins.ts'
import { hasPride26Badge } from '@/helpers/user-campaigns.ts'
import { getSkinEars } from '@/platform/app-lib/skins/commands'
import { useRootBreadcrumb } from '@/shared/breadcrumbs'
import { appMessages } from '@/utils/app-messages'

const { formatMessage } = useVIntl()
const demoBannerDismissed = useStorage('noctrinth:skins-demo-banner-dismissed', false)

useRootBreadcrumb({
	slot: 'root',
	id: 'skins',
	label: () => formatMessage(appMessages.skinSelectorLabel),
	to: '/skins',
	visual: { type: 'icon', component: ShirtIcon },
})

type UnlistenFn = () => void
type VirtualSkinSectionListExpose = {
	getAddSkinButtonElement: () => HTMLElement | null | undefined
}

const PENDING_SKIN_REFRESH_DELAY_MS = 11_000
const USER_CHECK_INTERVAL_MS = 1_000
const DEFAULT_SKIN_SECTION_SORT_ORDER = ['Default skins', 'Modrinth Pride']
const EARS_NOTICE_PLACEHOLDER = '__EARS_MOD_NAME__'
const messages = defineMessages({
	yggdrasilSkins: {
		id: 'app.yggdrasil.skins',
		defaultMessage: 'Manage your equipped skin on your Yggdrasil server.',
	},
	capeFrom: { id: 'app.skins.cape-from', defaultMessage: 'Cape from {source}' },
	modrinthPrideSection: {
		id: 'app.skins.section.modrinth-pride',
		defaultMessage: 'Modrinth Pride',
	},
	modrinthPrideTooltip: {
		id: 'app.skins.section.modrinth-pride.tooltip',
		defaultMessage:
			'You received these skins for donating to a Modrinth Pride fundraiser during Pride Month.',
	},
	modrinthSection: {
		id: 'app.skins.section.modrinth',
		defaultMessage: 'Modrinth',
	},
	defaultSkinsSection: {
		id: 'app.skins.section.default-skins',
		defaultMessage: 'Default skins',
	},
	mineconEarth2017Section: {
		id: 'app.skins.section.minecon-earth-2017',
		defaultMessage: 'MINECON Earth 2017',
	},
	buildersAndBiomesSection: {
		id: 'app.skins.section.builders-and-biomes',
		defaultMessage: 'Builders & Biomes',
	},
	stridingHeroSection: {
		id: 'app.skins.section.striding-hero',
		defaultMessage: 'Striding Hero',
	},
	theGardenAwakensSection: {
		id: 'app.skins.section.the-garden-awakens',
		defaultMessage: 'The Garden Awakens',
	},
	chaseTheSkiesSection: {
		id: 'app.skins.section.chase-the-skies',
		defaultMessage: 'Chase the Skies',
	},
	theCopperAgeSection: {
		id: 'app.skins.section.the-copper-age',
		defaultMessage: 'The Copper Age',
	},
	mountsOfMayhemSection: {
		id: 'app.skins.section.mounts-of-mayhem',
		defaultMessage: 'Mounts of Mayhem',
	},
	tinyTakeoverSection: {
		id: 'app.skins.section.tiny-takeover',
		defaultMessage: 'Tiny Takeover',
	},
	chaosCubedSection: {
		id: 'app.skins.section.chaos-cubed',
		defaultMessage: 'Chaos Cubed',
	},
	dungeonsHeroSection: {
		id: 'app.skins.section.dungeons-hero',
		defaultMessage: 'Dungeons Hero',
	},
	dungeonsIIHeroSection: {
		id: 'app.skins.section.dungeons-ii-hero',
		defaultMessage: 'Dungeons II Hero',
	},
	wildernessBoundSection: {
		id: 'app.skins.section.wilderness-bound',
		defaultMessage: 'Wilderness Bound',
	},
	rateLimitTitle: {
		id: 'app.skins.rate-limit.title',
		defaultMessage: 'Slow down!',
	},
	rateLimitText: {
		id: 'app.skins.rate-limit.text',
		defaultMessage:
			"You're changing your skin too frequently. Mojang's servers have temporarily blocked further requests. Please wait a moment before trying again.",
	},
	droppedFileErrorTitle: {
		id: 'app.skins.dropped-file-error.title',
		defaultMessage: 'Error processing file',
	},
	droppedFileErrorText: {
		id: 'app.skins.dropped-file-error.text',
		defaultMessage: 'Failed to read the dropped file.',
	},
	reorderSkinErrorTitle: {
		id: 'app.skins.reorder-error.title',
		defaultMessage: 'Failed to reorder skins',
	},
	reorderSkinErrorText: {
		id: 'app.skins.reorder-error.text',
		defaultMessage: 'Your skin order could not be saved.',
	},
	deleteSkinTitle: {
		id: 'app.skins.delete-modal.title',
		defaultMessage: 'Are you sure you want to delete this skin?',
	},
	deleteSkinDescription: {
		id: 'app.skins.delete-modal.description',
		defaultMessage: 'This will permanently delete the selected skin. This action cannot be undone.',
	},
	previewingBadge: {
		id: 'app.skins.previewing-badge',
		defaultMessage: 'Previewing',
	},
	applyButton: {
		id: 'app.skins.apply-button',
		defaultMessage: 'Apply',
	},
	demoApplyTooltip: {
		id: 'app.skins.demo.apply-tooltip',
		defaultMessage: 'Sign in to apply skins.',
	},
	editSkinButton: {
		id: 'app.skins.preview.edit-button',
		defaultMessage: 'Edit skin',
	},
	earsFeatureNotice: {
		id: 'app.skins.ears-feature-notice',
		defaultMessage: 'This skin uses features from the {ears} mod',
	},
	toggleEarsFeaturesOff: {
		id: 'app.skins.toggle-ears-features-off',
		defaultMessage: 'Toggle off',
	},
	toggleEarsFeaturesOn: {
		id: 'app.skins.toggle-ears-features-on',
		defaultMessage: 'Toggle on',
	},
	demoTitle: {
		id: 'app.skins.demo.title',
		defaultMessage: 'Editing with a demo account',
	},
	demoDescription: {
		id: 'app.skins.demo.description',
		defaultMessage: 'Sign in to your Minecraft account to save and apply skins!',
	},
	signInButton: {
		id: 'app.skins.sign-in.button',
		defaultMessage: 'Sign in to Microsoft',
	},
	elySkinsPageTitle: {
		id: 'ely-skins.page-title',
		defaultMessage: 'Skins',
	},
	elySkinsDescription: {
		id: 'ely-skins.description',
		defaultMessage:
			"Skins for Ely.by accounts are managed on the Ely.by website. The button below opens it in a window right here in the app — if you aren't signed in, Ely.by will ask you to log in first. Once you close the window, the preview updates automatically.",
	},
	elySignInNeededTitle: {
		id: 'app.skins.ely.sign-in-needed.title',
		defaultMessage: 'Ely.by did not accept the change',
	},
	elySignInNeededText: {
		id: 'app.skins.ely.sign-in-needed.text',
		defaultMessage:
			'Ely.by needs you signed in on its website for this. Use "Web editor" to sign in, then try again.',
	},
	elyMySkinsTitle: {
		id: 'app.skins.ely.my-skins.title',
		defaultMessage: 'Your Ely.by skins',
	},
	elyMySkinsEmpty: {
		id: 'app.skins.ely.my-skins.empty',
		defaultMessage: 'Nothing uploaded yet. Add a skin with the tile below, or drop a PNG onto it.',
	},
	elySkinsChangeButton: {
		id: 'ely-skins.change-button',
		defaultMessage: 'Web editor',
	},
	refreshPreviewButton: {
		id: 'ely-skins.refresh-button',
		defaultMessage: 'Refresh preview',
	},
	elySkinsDefaultNotice: {
		id: 'ely-skins.default-notice',
		defaultMessage:
			"This account has no custom skin uploaded (or it couldn't be loaded), so the default skin is shown.",
	},
})

const editSkinModal = useTemplateRef('editSkinModal')
const addSkinFileInput = useTemplateRef<HTMLInputElement>('addSkinFileInput')
const skinSectionList = useTemplateRef<VirtualSkinSectionListExpose>('skinSectionList')
const elySkinSectionList = useTemplateRef<VirtualSkinSectionListExpose>('elySkinSectionList')

const notifications = injectNotificationManager()
const { addNotification, handleError } = notifications
const auth = injectAuth()
const client = injectModrinthClient()

const appSettings = useAppSettings()
const skins = ref<Skin[]>([])
const capes = ref<Cape[]>([])
const offline = ref(!navigator.onLine)

const minecraftAccounts = injectMinecraftAccounts()
const currentUser = ref(undefined)
const currentUserId = ref<string | undefined>(undefined)
const userLoaded = ref(false)

type ElySelectedAccount = {
	profile: {
		id: string
		name: string
	}
	auth_provider?: string
}

/**
 * The currently selected account when it is an Ely.by account. Ely.by skins
 * are managed on the ely.by website, so the Skins tab shows a read-only
 * preview rather than the Microsoft skin-management UI.
 */
const elyAccount = computed<ElySelectedAccount | undefined>(() => {
	const selected = minecraftAccounts.value?.selectedAccount as ElySelectedAccount | undefined
	if (selected && selected.auth_provider === 'ely_by') {
		return selected
	}
	return undefined
})

const yggdrasilAccount = computed(() => {
	const selected = minecraftAccounts.value?.selectedAccount
	return isYggdrasilAccount(selected) ? selected : undefined
})
const {
	data: yggdrasilTextures,
	isFetching: isFetchingYggdrasilTextures,
	refetch: refreshYggdrasilTextures,
} = useYggdrasilTextures(() => yggdrasilAccount.value)
const canManageBuiltInSkins = computed(() => !!currentUser.value || !!yggdrasilAccount.value)
const canEditSelectedSkin = computed(
	() =>
		!!selectedSkin.value && (!yggdrasilAccount.value || selectedSkin.value.source !== 'default'),
)

async function refreshYggdrasilSkins() {
	if (!yggdrasilAccount.value) return
	await Promise.all([refreshYggdrasilTextures(), loadSkins()])
	await minecraftAccounts.value?.refreshValues()
}
const offlineAccount = computed<ElySelectedAccount | undefined>(() => {
	const selected = minecraftAccounts.value?.selectedAccount as ElySelectedAccount | undefined
	return selected?.auth_provider === 'offline' ? selected : undefined
})

/**
 * The cape an offline name has anywhere that hands them out — a licensed
 * player's own, OptiFine's, LabyMod's — so the preview wears what the game
 * will, where the game can see it.
 */
const offlineCape = ref<{ source: PlayerCapeSource; texture: string } | null>(null)
watch(
	() => offlineAccount.value?.profile.name,
	async (name) => {
		offlineCape.value = null
		if (!name) return
		const cape = await offline_player_cape(name).catch(() => null)
		if (offlineAccount.value?.profile.name === name) offlineCape.value = cape
	},
	{ immediate: true },
)

const CAPE_SOURCE_NAMES: Record<PlayerCapeSource, string> = {
	local: 'Noctrinth',
	ely_by: 'Ely.by',
	mojang: 'Minecraft',
	little_skin: 'LittleSkin',
	opti_fine: 'OptiFine',
	laby_mod: 'LabyMod',
	minecraft_capes: 'MinecraftCapes',
	skin_mc: 'SkinMC',
}

/** Bumped when the embedded Ely.by skin window closes to refetch the texture. */
const elySkinRefresh = ref(0)

const elySkinTexture = ref('')
const elySkinVariant = ref<'CLASSIC' | 'SLIM'>('CLASSIC')
const elyCapeTexture = ref<string | undefined>(undefined)
/** True when the user has no custom skin / fetch failed — Steve is shown. */
const elySkinIsFallback = ref(false)

// Ely.by has no skin API, but the catalogue listing is public and the ID it
// returns is exactly what the site's own "wear" call takes. That is enough to
// draw the account's skins here and put one on without leaving the app.
const elySkins = ref<ElyUploadedSkin[]>([])
const elySkinsLoading = ref(false)
const elyWearingId = ref<number | null>(null)
const elyCurrentSkinUrl = ref<string | null>(null)
const elyTextures = ref<Record<number, string>>({})
const elyPendingSkin = ref<Skin | null>(null)

/** Ely.by texture URLs come back over either scheme; compare without one. */
function sameTexture(a: string | null | undefined, b: string | null | undefined) {
	if (!a || !b) return false
	return a.replace(/^https?:/, '') === b.replace(/^https?:/, '')
}

// Presented through the same grid the Microsoft account uses, so an Ely.by
// account gets the real skin list rather than a page of buttons.
/**
 * What a texture is, in a few characters.
 *
 * A tile's preview is drawn once and kept, on disk, under a key made from the
 * skin it is of — so the key has to say what it was drawn from as well. An
 * Ely.by skin is on screen before its texture has been fetched, and would
 * otherwise be remembered as the placeholder it was first drawn from.
 */
function textureFingerprint(texture: string | undefined): string {
	if (!texture) return 'pending'

	let hash = 0
	for (let index = 0; index < texture.length; index++) {
		hash = (Math.imul(31, hash) + texture.charCodeAt(index)) | 0
	}

	return (hash >>> 0).toString(36)
}

const elySkinsAsSkins = computed<Skin[]>(() =>
	elySkins.value.map((skin) => {
		const texture = elyTextures.value[skin.id]

		return {
			texture_key: `ely:${skin.id}:${textureFingerprint(texture)}`,
			variant: skin.is_slim ? 'SLIM' : 'CLASSIC',
			texture: texture ?? ELY_FALLBACK_SKIN,
			source: 'custom_external' as const,
			is_equipped: sameTexture(skin.skin_url, elyCurrentSkinUrl.value),
		}
	}),
)

/** The Ely.by skin a tile is of, from the key that also carries its texture. */
function elySkinId(skin: Skin): number {
	return Number(skin.texture_key.split(':')[1])
}

function isElySkinSelected(skin: Skin) {
	return elyPendingSkin.value
		? elyPendingSkin.value.texture_key === skin.texture_key
		: skin.is_equipped
}

function isElySkinActive(skin: Skin) {
	return skin.is_equipped
}

async function loadElySkins() {
	const username = elyAccount.value?.profile.name
	if (!username) {
		elySkins.value = []
		elyCurrentSkinUrl.value = null
		return
	}

	elySkinsLoading.value = true
	try {
		const [items, current] = await Promise.all([
			listElySkins(username),
			getElyCurrentSkinUrl(username).catch(() => null),
		])
		elySkins.value = items
		elyCurrentSkinUrl.value = current
		// The grid can draw as soon as the list is known; waiting for every
		// texture first is what made opening the page feel slow.
		elySkinsLoading.value = false

		// Textures have to come through Rust: ely.by serves them without CORS
		// headers, and a tainted canvas bakes to nothing at all. They land one
		// by one so tiles fill in as they arrive.
		await Promise.all(
			items.map(async (skin) => {
				try {
					const texture = await getElyCatalogueTexture(skin.skin_url)
					elyTextures.value = { ...elyTextures.value, [skin.id]: texture }
				} catch {
					// Leave the placeholder; one bad texture is not worth a notification.
				}
			}),
		)
	} catch (error) {
		// This runs on every refresh, so a dropped connection must not raise a
		// notification each time — the grid simply keeps what it had.
		console.warn('Could not load the Ely.by skin list', error)
	} finally {
		elySkinsLoading.value = false
	}
}

/**
 * Waits for Ely.by to actually report the new skin.
 *
 * Their site takes its time — uploads and deletions have been observed at four
 * to eight seconds — so a fixed delay either gives up too early or wastes time.
 * Polling the cheap textures endpoint answers as soon as it is true.
 */
async function waitForElySkin(targetUrl: string | undefined, timeoutMs = 25000) {
	const username = elyAccount.value?.profile.name
	if (!username) return false

	const deadline = Date.now() + timeoutMs
	while (Date.now() < deadline) {
		await new Promise((resolve) => setTimeout(resolve, 1500))
		const current = await getElyCurrentSkinUrl(username).catch(() => null)
		if (current && (!targetUrl || sameTexture(current, targetUrl))) {
			elyCurrentSkinUrl.value = current
			return true
		}
	}

	return false
}

/**
 * Wears a skin, then re-reads the texture to see whether it took.
 *
 * The website call cannot answer back through the embedded window, so the
 * texture is the only evidence. If it did not change, the session is almost
 * certainly missing and the window is opened for the user to sign in.
 */
/**
 * Picking a tile only previews it, the same way the Microsoft flow does.
 * Nothing reaches Ely.by until Apply, so browsing costs no requests.
 */
function requestElySkin(skin: Skin) {
	if (elyWearingId.value !== null) return
	elyPendingSkin.value = skin.is_equipped ? null : skin
}

const elyHasPendingChange = computed(() => elyPendingSkin.value !== null)

const elyUploadInput = ref<HTMLInputElement | null>(null)

function openElyUpload() {
	if (elyWearingId.value !== null) return
	elyUploadInput.value?.click()
}

/**
 * Uploads a local PNG to Ely.by and wears it.
 *
 * The catalogue is the only place Ely.by keeps skins, so a new file has to be
 * uploaded before it can be worn — the site does the same thing.
 */
async function onElyUploadChange(event: Event) {
	const input = event.target as HTMLInputElement
	const file = input.files?.[0]
	input.value = ''
	if (!file) return

	await uploadElySkinFile(file)
}

const isElyDragActive = ref(false)

function onElyDragOver(event: DragEvent) {
	event.preventDefault()
	isElyDragActive.value = elyWearingId.value === null
}

function onElyDragLeave() {
	isElyDragActive.value = false
}

async function onElyDrop(event: DragEvent) {
	event.preventDefault()
	isElyDragActive.value = false
	if (elyWearingId.value !== null) return

	const file = Array.from(event.dataTransfer?.files ?? []).find(
		(candidate) => candidate.type === 'image/png' || isSkinImagePath(candidate.name),
	)
	if (!file) return

	await uploadElySkinFile(file)
}

async function uploadElySkinFile(file: File) {
	await openElyAddDialog(new Uint8Array(await file.arrayBuffer()))
}

/** The texture waiting in the add dialog, kept here because the upload needs it. */
const elyAddBytes = ref<Uint8Array | null>(null)

/**
 * Shows the picked texture before it goes anywhere.
 *
 * The Microsoft flow asks about the model before adding a skin, and Ely.by has
 * the same two models — it just has no capes to ask about.
 */
async function openElyAddDialog(bytes: Uint8Array) {
	if (elyWearingId.value !== null) return

	const texture = `data:image/png;base64,${arrayBufferToBase64(bytes)}`
	let detected: SkinModel = 'CLASSIC'
	try {
		detected = await determineModelType(texture)
	} catch {
		// Unreadable texture: the dialog opens on the wide model, which the user
		// can still change.
	}

	elyAddBytes.value = bytes
	elyEditModal.value?.showNew(new MouseEvent('click'), texture, detected)
}

/** Uploads the texture the add dialog is holding, with the model chosen there. */
async function addElySkin(isSlim: boolean) {
	const bytes = elyAddBytes.value
	if (!bytes || elyEditSaving.value) return

	elyEditSaving.value = true
	try {
		await uploadElySkinBytes(bytes, isSlim)
	} finally {
		elyEditSaving.value = false
		elyAddBytes.value = null
		elyEditModal.value?.hide()
	}
}

/**
 * Uploads raw PNG bytes to Ely.by and waits for the account to wear them.
 *
 * Takes bytes rather than a `File` because a native drag and drop never
 * produces one: Tauri intercepts the OS drop and hands over a path, which the
 * backend reads for us.
 */
async function uploadElySkinBytes(bytes: Uint8Array, isSlim?: boolean) {
	elyWearingId.value = -1
	const before = elyCurrentSkinUrl.value
	try {
		await uploadElySkin(elyUsername(), `data:image/png;base64,${arrayBufferToBase64(bytes)}`)

		// The upload URL is not known ahead of time, so this waits for the worn
		// skin to become anything other than what it was.
		const changed = await waitForElySkin(undefined)
		if (changed && !sameTexture(elyCurrentSkinUrl.value, before)) {
			elyPendingSkin.value = null
			await applyModelToNewElySkin(isSlim)
			refreshElySkin()
		} else {
			reportElySignInNeeded()
		}
	} catch (error) {
		handleError(error)
	} finally {
		elyWearingId.value = null
	}
}

/**
 * Puts the chosen model on the skin that was just uploaded.
 *
 * Ely.by decides the model itself when a texture arrives, so the choice made in
 * the add dialog is applied afterwards — and only when the two disagree, to
 * save a round trip through the website.
 */
async function applyModelToNewElySkin(isSlim: boolean | undefined) {
	if (isSlim === undefined) return

	const username = elyAccount.value?.profile.name
	if (!username) return

	const items = await listElySkins(username).catch(() => null)
	if (!items) return
	elySkins.value = items

	const uploaded = items.find((item) => sameTexture(item.skin_url, elyCurrentSkinUrl.value))
	if (!uploaded || uploaded.is_slim === isSlim) return

	await editElySkin(username, uploaded.id, { isSlim })
	await waitForElyModel(uploaded.id, isSlim)
}

/**
 * Says the request did not land, without hijacking the screen.
 *
 * Ely.by only accepts these calls with a website session, and the launcher has
 * no way to create one. Opening the site unprompted is worse than saying so:
 * the button in the header is there for when the user wants it.
 */
/**
 * The Ely.by account the writes are for. The backend refuses one when the
 * site is signed in as somebody else, so it has to be told who that is.
 */
function elyUsername(): string {
	const username = elyAccount.value?.profile.name
	if (!username) throw new Error('No Ely.by account is selected')
	return username
}

function reportElySignInNeeded() {
	addNotification({
		type: 'error',
		title: formatMessage(messages.elySignInNeededTitle),
		text: formatMessage(messages.elySignInNeededText),
	})
}

const elyEditModal = useTemplateRef<InstanceType<typeof NoctrinthElySkinModal>>('elyEditModal')
const elyEditSaving = ref(false)

function openElyEdit(skin: Skin, event: MouseEvent) {
	if (elyWearingId.value !== null) return
	elyEditModal.value?.show(event, skin)
}

/**
 * Waits for the catalogue to agree that the model changed.
 *
 * The website call cannot answer back from the embedded window, so the public
 * listing is the evidence — the same trick the wear flow uses with the texture.
 */
async function waitForElyModel(id: number, isSlim: boolean, timeoutMs = 20000) {
	const username = elyAccount.value?.profile.name
	if (!username) return false

	const deadline = Date.now() + timeoutMs
	while (Date.now() < deadline) {
		await new Promise((resolve) => setTimeout(resolve, 1500))
		const items = await listElySkins(username).catch(() => null)
		const entry = items?.find((item) => item.id === id)
		if (entry && entry.is_slim === isSlim) {
			elySkins.value = items ?? elySkins.value
			return true
		}
	}

	return false
}

/** Changes the model of one of the account's Ely.by skins. */
async function saveElyEdit(skin: Skin, isSlim: boolean) {
	const id = elySkinId(skin)
	if (!Number.isFinite(id) || elyEditSaving.value) return

	elyEditSaving.value = true
	try {
		await editElySkin(elyUsername(), id, { isSlim })
		if (await waitForElyModel(id, isSlim)) {
			// The pending pick holds a copy of the old model, so it would show the
			// wrong arms until the next click.
			if (elyPendingSkin.value?.texture_key === skin.texture_key) {
				elyPendingSkin.value = null
			}
			await loadElySkins()
			if (skin.is_equipped) refreshElySkin()
			elyEditModal.value?.hide()
		} else {
			reportElySignInNeeded()
		}
	} catch (error) {
		handleError(error)
	} finally {
		elyEditSaving.value = false
	}
}

/** Deletes a skin from the account's Ely.by catalogue. */
async function deleteElySkin(skin: Skin) {
	const id = elySkinId(skin)
	if (!Number.isFinite(id) || elyWearingId.value !== null) return

	elyWearingId.value = id
	try {
		await removeElySkin(elyUsername(), id)
		await new Promise((resolve) => setTimeout(resolve, 3000))
		if (elyPendingSkin.value?.texture_key === skin.texture_key) {
			elyPendingSkin.value = null
		}
		await loadElySkins()
	} catch (error) {
		handleError(error)
	} finally {
		elyWearingId.value = null
	}
}

function resetElySkin() {
	elyPendingSkin.value = null
}

function applyPendingElySkin() {
	const skin = elyPendingSkin.value
	if (skin) void applyElySkin(skin)
}

/** The preview shows the pending pick, falling back to what is actually worn. */
const elyPreviewTexture = computed(
	() => elyPendingSkin.value?.texture ?? elySkinTexture.value ?? ELY_FALLBACK_SKIN,
)

/** The catalogue entry for the skin currently on the account, when it has one. */
const elyWornSkin = computed(() =>
	elySkins.value.find((entry) => sameTexture(entry.skin_url, elyCurrentSkinUrl.value)),
)

/**
 * Which arms the worn skin is drawn with.
 *
 * Ely.by's own flag decides this in game, so it decides it here too — reading
 * the texture only guesses, and the guess does not change when the model is
 * switched from the edit dialog. The guess stays as the fallback for a skin
 * that is worn but somehow not in the catalogue listing.
 */
const elyWornVariant = computed<'CLASSIC' | 'SLIM'>(() => {
	const worn = elyWornSkin.value
	if (!worn) return elySkinVariant.value
	return worn.is_slim ? 'SLIM' : 'CLASSIC'
})

const elyPreviewVariant = computed(() => elyPendingSkin.value?.variant ?? elyWornVariant.value)

async function applyElySkin(skin: Skin) {
	const id = elySkinId(skin)
	if (!Number.isFinite(id) || elyWearingId.value !== null) return

	elyWearingId.value = id
	try {
		await wearElySkin(elyUsername(), id)
		const target = elySkins.value.find((entry) => entry.id === id)?.skin_url
		if (await waitForElySkin(target)) {
			elyPendingSkin.value = null
			refreshElySkin()
		} else {
			reportElySignInNeeded()
		}
	} catch (error) {
		handleError(error)
	} finally {
		elyWearingId.value = null
	}
}

// Loads skin + cape + model variant for the active Ely.by account. The
// preview must never hang on an eternal loading state, so any failure falls
// back to the bundled Steve texture instead of an empty texture-src (which
// the renderer treats as "still loading" forever).
watch(
	// Keyed by username (not the account object) so the 1s account poll
	// can't retrigger the load every tick with identical data.
	() => [elyAccount.value?.profile.name, elySkinRefresh.value] as const,
	async ([username]) => {
		if (!username) return

		void loadElySkins()

		let texture: string
		let isFallback = false
		try {
			texture = await getElySkinTexture(username)
		} catch {
			texture = ELY_FALLBACK_SKIN
			isFallback = true
		}

		let variant: 'CLASSIC' | 'SLIM' = 'CLASSIC'
		try {
			variant = await determineModelType(texture)
		} catch {
			// Unreadable texture — keep the classic model.
		}

		const cape = await getElyCapeTexture(username)

		// The account may have changed while we were fetching.
		if (elyAccount.value?.profile.name !== username) return
		elySkinTexture.value = texture
		elySkinVariant.value = variant
		elyCapeTexture.value = cape ?? undefined
		elySkinIsFallback.value = isFallback
	},
	{ immediate: true },
)

/**
 * Opens the embedded Ely.by skin-management window. If the user is not signed
 * in to the Ely.by website, Ely.by itself redirects to its login page and
 * returns to the skin page once the user has logged in.
 */
function openElySkinPage() {
	ely_open_skin_window().catch(handleError)
}

/** Drops cached Ely.by textures and refetches the preview and account heads. */
function refreshElySkin() {
	clearElySkinCache()
	elySkinRefresh.value++
	void minecraftAccounts.value?.refreshValues()
}

let unlistenElySkinWindow: UnlistenFn | null = null

async function setupElySkinWindowListener() {
	unlistenElySkinWindow = await listen('ely-skin-window-closed', () => {
		// The skin may have just been changed on the website — drop the cached
		// texture and refetch so the preview reflects the new skin.
		clearElySkinCache()
		elySkinRefresh.value++
	})
}

const username = computed(() => currentUser.value?.profile?.name ?? undefined)
const selectedSkin = ref<Skin | null>(null)
const isApplyingSkin = ref(false)
const earsFeaturesEnabled = ref(true)
const selectedSkinHasEarsFeatures = ref(false)

const originalSelectedSkin = ref<Skin | null>(null)
const earsFeatureNoticeParts = computed(() => {
	const notice = formatMessage(messages.earsFeatureNotice, {
		ears: EARS_NOTICE_PLACEHOLDER,
	})
	const placeholderIndex = notice.indexOf(EARS_NOTICE_PLACEHOLDER)

	if (placeholderIndex === -1) {
		return {
			before: notice,
			after: '',
			hasEarsLink: false,
		}
	}

	return {
		before: notice.slice(0, placeholderIndex),
		after: notice.slice(placeholderIndex + EARS_NOTICE_PLACEHOLDER.length),
		hasEarsLink: true,
	}
})

const savedSkins = computed(() => {
	try {
		return filterSavedSkins(skins.value)
	} catch (error) {
		handleError(error as Error)
		return []
	}
})
const authServerQuery = useQuery({
	queryKey: ['authServerReachability'],
	queryFn: async () => {
		await check_reachable()
		return true
	},
	refetchInterval: 5 * 60 * 1000,
	retry: false,
	refetchOnWindowFocus: false,
})
const { data: modrinthUser } = useQuery({
	queryKey: computed(() => ['authenticated-user', 'campaigns', auth.user.value?.id]),
	queryFn: () => client.labrinth.users_v3.getAuthenticated(),
	enabled: () => !!auth.session_token.value,
	retry: false,
})
const hasModrinthPrideCampaign = computed(
	() => !!auth.session_token.value && hasPride26Badge(modrinthUser.value?.campaigns?.pride_26),
)
const defaultSkins = computed(() =>
	filterDefaultSkins(skins.value).filter(
		(skin) => skin.section !== 'Modrinth Pride' || hasModrinthPrideCampaign.value,
	),
)
const defaultSkinSections = computed(() => {
	const sections = new Map<string, Skin[]>()

	for (const skin of defaultSkins.value) {
		const section = skin.section ?? 'Default skins'
		const sectionSkins = sections.get(section)

		if (sectionSkins) {
			sectionSkins.push(skin)
		} else {
			sections.set(section, [skin])
		}
	}

	return Array.from(sections, ([section, skins]) => ({
		section,
		title: getDefaultSkinSectionTitle(section),
		infoTooltip: getDefaultSkinSectionInfoTooltip(section),
		skins,
	})).sort(
		(a, b) => getDefaultSkinSectionSortIndex(a.section) - getDefaultSkinSectionSortIndex(b.section),
	)
})

const currentCape = computed(() => {
	if (selectedSkin.value?.cape_id) {
		const overrideCape = capes.value.find((c) => c.id === selectedSkin.value?.cape_id)
		if (overrideCape) {
			return overrideCape
		}
	}
	return undefined
})

const skinTexture = computedAsync(async () => {
	const skin = selectedSkin.value
	if (skin?.texture) {
		try {
			return await get_normalized_skin_texture(skin)
		} catch (error) {
			if (skin.texture.startsWith('data:image/')) {
				return skin.texture
			}

			handleError(error as Error)
			return ''
		}
	}
	if (yggdrasilAccount.value) {
		return yggdrasilTextures.value?.skin ?? ELY_FALLBACK_SKIN
	}
	// With no account there is no skin to load, and an empty source is what the
	// renderer takes for "still loading" — so the preview stood empty for good.
	return currentUser.value || offlineAccount.value ? '' : ELY_FALLBACK_SKIN
})
const capeTexture = computed(() => {
	if (yggdrasilAccount.value) return yggdrasilTextures.value?.cape ?? undefined
	return (
		currentCape.value?.texture ?? (offlineAccount.value ? offlineCape.value?.texture : undefined)
	)
})
const skinVariant = computed(() => {
	if (selectedSkin.value?.variant) return selectedSkin.value.variant
	if (yggdrasilAccount.value) return yggdrasilTextures.value?.slim ? 'SLIM' : 'CLASSIC'
	return undefined
})
const skinNametag = computed(() =>
	appSettings.hideNametagSkinsPage
		? undefined
		: (yggdrasilAccount.value?.profile.name ??
			username.value ??
			offlineAccount.value?.profile.name),
)
const isSkinManagementReadOnly = computed(
	() =>
		(!!currentUser.value &&
			(offline.value || (authServerQuery.isError.value && !authServerQuery.isLoading.value))) ||
		(!!yggdrasilAccount.value && offline.value),
)
const hasPendingSkinChange = computed(
	() => !skinsMatch(selectedSkin.value, originalSelectedSkin.value),
)

let userCheckInterval: number | null = null
let pendingSkinRefreshTimeout: number | null = null
let unlistenAddSkinDragDrop: UnlistenFn | null = null
let isUnmounted = false

const isDraggingSkinFile = ref(false)
const isAddSkinButtonDragActive = ref(false)

const deleteSkinModal = ref()
const skinToDelete = ref<Skin | null>(null)

function confirmDeleteSkin(skin: Skin) {
	if (isSkinManagementReadOnly.value) return

	skinToDelete.value = skin
	deleteSkinModal.value?.show()
}

async function deleteSkin() {
	if (isSkinManagementReadOnly.value) return

	const deletedSkin = skinToDelete.value
	if (!deletedSkin) return

	try {
		await remove_custom_skin(deletedSkin)
		removeLocalSkin(deletedSkin)
	} catch (error) {
		handleError(error as Error)
	} finally {
		skinToDelete.value = null
	}
}

async function loadCapes() {
	// The Mojang skin/cape API only works for an active Microsoft account.
	if (!currentUser.value) {
		capes.value = []
		defaultCape.value = undefined
		return
	}
	try {
		capes.value = (await get_available_capes()) ?? []
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}

async function loadSkins() {
	if (!canManageBuiltInSkins.value) {
		skins.value = []
		selectedSkin.value = null
		originalSelectedSkin.value = null
		return
	}
	try {
		const loadedSkins = (await get_available_skins()) ?? []
		const loadedEquippedSkin = loadedSkins.find((s) => s.is_equipped)
		const locallyKnownEquippedSkin =
			originalSelectedSkin.value &&
			(loadedSkins.find((skin) => skinsMatch(skin, originalSelectedSkin.value)) ??
				(originalSelectedSkin.value.texture.startsWith('data:image/')
					? originalSelectedSkin.value
					: undefined))
		const shouldPreserveKnownEquippedSkin =
			isSkinManagementReadOnly.value &&
			locallyKnownEquippedSkin &&
			!skinsMatch(loadedEquippedSkin, locallyKnownEquippedSkin)

		skins.value =
			shouldPreserveKnownEquippedSkin && locallyKnownEquippedSkin
				? mergeEquippedSkin(loadedSkins, locallyKnownEquippedSkin)
				: loadedSkins
		selectedSkin.value = skins.value.find((s) => s.is_equipped) ?? null
		originalSelectedSkin.value = selectedSkin.value
	} catch (error) {
		if (canManageBuiltInSkins.value && error instanceof Error) {
			handleError(error)
		}
	}
}

function mergeEquippedSkin(list: Skin[], equippedSkin: Skin) {
	let foundEquippedSkin = false
	const mergedSkins = list.map((skin) => {
		const isEquipped = skinsMatch(skin, equippedSkin)
		foundEquippedSkin ||= isEquipped

		return {
			...skin,
			is_equipped: isEquipped,
		}
	})

	if (!foundEquippedSkin) {
		mergedSkins.unshift({
			...equippedSkin,
			is_equipped: true,
		})
	}

	return mergedSkins
}

function skinsMatch(a?: Skin | null, b?: Skin | null) {
	return (
		a?.source === b?.source &&
		a?.texture_key === b?.texture_key &&
		a?.variant === b?.variant &&
		(a?.cape_id ?? null) === (b?.cape_id ?? null)
	)
}

function skinsMatchIgnoringSource(a?: Skin | null, b?: Skin | null) {
	return (
		a?.texture_key === b?.texture_key &&
		a?.variant === b?.variant &&
		(a?.cape_id ?? null) === (b?.cape_id ?? null)
	)
}

function isSkinSelected(skin: Skin) {
	return skinsMatch(selectedSkin.value, skin)
}

function isSkinActive(skin: Skin) {
	return hasPendingSkinChange.value && skinsMatch(originalSelectedSkin.value, skin)
}

function getErrorMessage(error: unknown) {
	if (error instanceof Error) return error.message
	if (
		typeof error === 'object' &&
		error !== null &&
		'message' in error &&
		typeof error.message === 'string'
	) {
		return error.message
	}
	return String(error)
}

function isMinecraftSkinRateLimitError(error: unknown) {
	const message = getErrorMessage(error)
	return message.includes('429 Too Many Requests') || message.includes('client error (429')
}

function getDefaultSkinSectionTitle(section?: string) {
	switch (section) {
		case 'Modrinth Pride':
			return formatMessage(messages.modrinthPrideSection)
		case 'Modrinth':
			return formatMessage(messages.modrinthSection)
		case 'MINECON Earth 2017':
			return formatMessage(messages.mineconEarth2017Section)
		case 'Builders & Biomes':
			return formatMessage(messages.buildersAndBiomesSection)
		case 'Striding Hero':
			return formatMessage(messages.stridingHeroSection)
		case 'The Garden Awakens':
			return formatMessage(messages.theGardenAwakensSection)
		case 'Chase the Skies':
			return formatMessage(messages.chaseTheSkiesSection)
		case 'The Copper Age':
			return formatMessage(messages.theCopperAgeSection)
		case 'Mounts of Mayhem':
			return formatMessage(messages.mountsOfMayhemSection)
		case 'Tiny Takeover':
			return formatMessage(messages.tinyTakeoverSection)
		case 'Chaos Cubed':
			return formatMessage(messages.chaosCubedSection)
		case 'Dungeons Hero':
			return formatMessage(messages.dungeonsHeroSection)
		case 'Dungeons II Hero':
			return formatMessage(messages.dungeonsIIHeroSection)
		case 'Wilderness Bound':
			return formatMessage(messages.wildernessBoundSection)
		case 'Default skins':
			return formatMessage(messages.defaultSkinsSection)
		default:
			return section ?? formatMessage(messages.defaultSkinsSection)
	}
}

function getDefaultSkinSectionInfoTooltip(section: string) {
	switch (section) {
		case 'Modrinth Pride':
			return formatMessage(messages.modrinthPrideTooltip)
		default:
			return undefined
	}
}

function getDefaultSkinSectionSortIndex(section: string) {
	const index = DEFAULT_SKIN_SECTION_SORT_ORDER.indexOf(section)
	return index === -1 ? DEFAULT_SKIN_SECTION_SORT_ORDER.length : index
}

function changeSkin(newSkin: Skin) {
	if (isSkinManagementReadOnly.value) return

	selectedSkin.value = newSkin
}

function resetSelectedSkin() {
	selectedSkin.value =
		skins.value.find((skin) => skinsMatch(skin, originalSelectedSkin.value)) ??
		originalSelectedSkin.value
}

function removeLocalSkin(deletedSkin: Skin) {
	const nextSkins = skins.value.filter((skin) => !skinsMatch(skin, deletedSkin))
	skins.value = nextSkins

	if (selectedSkin.value && skinsMatch(selectedSkin.value, deletedSkin)) {
		selectedSkin.value =
			nextSkins.find((skin) => skinsMatch(skin, originalSelectedSkin.value)) ??
			nextSkins.find((skin) => skin.is_equipped) ??
			null
	}

	if (originalSelectedSkin.value && skinsMatch(originalSelectedSkin.value, deletedSkin)) {
		originalSelectedSkin.value = nextSkins.find((skin) => skin.is_equipped) ?? null
	}
}

function setLocallyEquippedSkin(skinToApply: Skin) {
	skins.value = skins.value.map((skin) => ({
		...skin,
		is_equipped: skinsMatch(skin, skinToApply),
	}))
	originalSelectedSkin.value =
		skins.value.find((skin) => skinsMatch(skin, skinToApply)) ?? skinToApply
	selectedSkin.value = originalSelectedSkin.value
	void minecraftAccounts.value?.setEquippedSkin(originalSelectedSkin.value)
}

function insertLocalSkin(savedSkin: Skin) {
	const firstNonCustomSkinIndex = skins.value.findIndex((skin) => skin.source !== 'custom')

	if (firstNonCustomSkinIndex === -1) {
		skins.value = [...skins.value, savedSkin]
		return
	}

	const nextSkins = [...skins.value]
	nextSkins.splice(firstNonCustomSkinIndex, 0, savedSkin)
	skins.value = nextSkins
}

function updateLocalSkin(savedSkin: Skin, applied: boolean, previousSkin?: Skin) {
	let foundSkin = false
	const replacesSelectedSkin =
		selectedSkin.value?.texture_key === savedSkin.texture_key ||
		(previousSkin ? skinsMatch(selectedSkin.value, previousSkin) : false)
	const replacesOriginalSkin =
		originalSelectedSkin.value?.texture_key === savedSkin.texture_key ||
		(previousSkin ? skinsMatch(originalSelectedSkin.value, previousSkin) : false)

	skins.value = skins.value.map((skin) => {
		const isUpdatedSkin = skin.texture_key === savedSkin.texture_key
		const isPreviousSkin = previousSkin && skinsMatch(skin, previousSkin)

		if (isUpdatedSkin || isPreviousSkin) {
			foundSkin = true
			return {
				...savedSkin,
				is_equipped: applied || savedSkin.is_equipped,
			}
		}

		return {
			...skin,
			is_equipped: applied ? false : skin.is_equipped,
		}
	})

	if (!foundSkin) {
		insertLocalSkin({
			...savedSkin,
			is_equipped: applied || savedSkin.is_equipped,
		})
	}

	if (applied) {
		const locallyEquippedSkin =
			skins.value.find((skin) => skin.texture_key === savedSkin.texture_key) ?? savedSkin

		originalSelectedSkin.value = locallyEquippedSkin
		selectedSkin.value = locallyEquippedSkin
		void minecraftAccounts.value?.setEquippedSkin(locallyEquippedSkin)
	} else {
		const locallySavedSkin =
			skins.value.find((skin) => skin.texture_key === savedSkin.texture_key) ?? savedSkin

		if (replacesSelectedSkin) {
			selectedSkin.value = locallySavedSkin
		}

		if (replacesOriginalSkin) {
			originalSelectedSkin.value = locallySavedSkin
		}
	}
}

async function reorderSavedSkins(orderedSkins: Skin[]) {
	const previousSkins = skins.value
	const previousSelectedSkin = selectedSkin.value
	const previousOriginalSelectedSkin = originalSelectedSkin.value
	const orderedTextureKeys = orderedSkins.map((skin) => skin.texture_key)
	const orderedTextureKeySet = new Set(orderedTextureKeys)
	const remainingSavedSkins = previousSkins.filter(
		(skin) => skin.source !== 'default' && !orderedTextureKeySet.has(skin.texture_key),
	)
	const defaultSkins = previousSkins.filter((skin) => skin.source === 'default')
	const nextSavedSkins = [...orderedSkins, ...remainingSavedSkins]

	skins.value = [...nextSavedSkins, ...defaultSkins]

	try {
		const persistedSavedSkins = await preserveExternalSkins(nextSavedSkins)

		if (persistedSavedSkins.some((skin, index) => skin !== nextSavedSkins[index])) {
			skins.value = [...persistedSavedSkins, ...defaultSkins]
		}

		await set_custom_skin_order(
			persistedSavedSkins
				.filter((skin) => skin.source === 'custom')
				.map((skin) => skin.texture_key),
		)
	} catch (error) {
		skins.value = previousSkins
		selectedSkin.value = previousSelectedSkin
		originalSelectedSkin.value = previousOriginalSelectedSkin
		addNotification({
			type: 'error',
			title: formatMessage(messages.reorderSkinErrorTitle),
			text: error instanceof Error ? error.message : formatMessage(messages.reorderSkinErrorText),
		})
		await loadSkins()
	}
}

async function preserveExternalSkins(skinsToPersist: Skin[]) {
	const preservedSkins: Skin[] = []

	for (const skin of skinsToPersist) {
		if (skin.source !== 'custom_external') {
			preservedSkins.push(skin)
			continue
		}

		const textureBlob = await normalize_skin_texture(skin.texture)
		const capeId = skin.cape_id ? capes.value.find((cape) => cape.id === skin.cape_id) : undefined
		const savedSkin = await save_custom_skin(skin, textureBlob, skin.variant, capeId, false)
		const preservedSkin: Skin = {
			...savedSkin,
			source: 'custom',
			is_equipped: skin.is_equipped,
		}

		if (skinsMatchIgnoringSource(selectedSkin.value, skin)) {
			selectedSkin.value = preservedSkin
		}

		if (skinsMatchIgnoringSource(originalSelectedSkin.value, skin)) {
			originalSelectedSkin.value = preservedSkin
			void minecraftAccounts.value?.setEquippedSkin(preservedSkin)
		}

		preservedSkins.push(preservedSkin)
	}

	return preservedSkins
}

function schedulePendingSkinRefresh() {
	if (pendingSkinRefreshTimeout !== null) {
		window.clearTimeout(pendingSkinRefreshTimeout)
	}

	const pendingProfileId = currentUserId.value

	pendingSkinRefreshTimeout = window.setTimeout(async () => {
		pendingSkinRefreshTimeout = null

		if (isUnmounted) {
			return
		}

		try {
			if (pendingProfileId) {
				await flush_pending_skin_change_for_profile(pendingProfileId)
			} else {
				await flush_pending_skin_change()
			}
		} catch (error) {
			handleError(error as Error)
			schedulePendingSkinRefresh()
			return
		}

		if (minecraftAccounts.value) {
			await minecraftAccounts.value.refreshValues()
		}

		await loadCapes()
		await loadSkins()
	}, PENDING_SKIN_REFRESH_DELAY_MS)
}

async function applySelectedSkin() {
	const skinToApply = selectedSkin.value
	if (
		!canManageBuiltInSkins.value ||
		!skinToApply ||
		!hasPendingSkinChange.value ||
		isApplyingSkin.value ||
		isSkinManagementReadOnly.value
	)
		return

	isApplyingSkin.value = true
	try {
		if (yggdrasilAccount.value && originalSelectedSkin.value?.source === 'custom_external') {
			await preserveExternalSkins([originalSelectedSkin.value]).catch(() => undefined)
		}
		await equip_skin(skinToApply)
		setLocallyEquippedSkin(skinToApply)
		if (yggdrasilAccount.value) {
			await refreshYggdrasilTextures()
			await minecraftAccounts.value?.refreshValues()
		} else {
			schedulePendingSkinRefresh()
		}
	} catch (error) {
		if (isMinecraftSkinRateLimitError(error)) {
			notifications.addNotification({
				type: 'error',
				title: formatMessage(messages.rateLimitTitle),
				text: formatMessage(messages.rateLimitText),
			})
		} else {
			handleError(error as Error)
		}
	} finally {
		isApplyingSkin.value = false
	}
}

async function onSkinSaved(options: { applied: boolean; skin?: Skin; previousSkin?: Skin }) {
	if (options.skin) {
		updateLocalSkin(options.skin, options.applied, options.previousSkin)
	}

	if (!options.skin) {
		await loadCapes()
		await loadSkins()
	}

	if (options.applied) {
		if (yggdrasilAccount.value) {
			await refreshYggdrasilTextures()
			await minecraftAccounts.value?.refreshValues()
		} else {
			schedulePendingSkinRefresh()
		}
	}
}

async function loadCurrentUser() {
	try {
		const defaultId = await get_default_user()
		currentUserId.value = defaultId

		const allAccounts = await users()
		currentUser.value = allAccounts.find((acc) => acc.profile.id === defaultId)
	} catch (e) {
		handleError(e as Error)
		currentUser.value = undefined
		currentUserId.value = undefined
	} finally {
		userLoaded.value = true
	}
}

async function login() {
	minecraftAccounts.value?.setLoginDisabled(true)
	const loggedIn = await login_flow().catch(handleSevereError)

	if (loggedIn && minecraftAccounts.value) {
		await minecraftAccounts.value.refreshValues()
	}

	minecraftAccounts.value?.setLoginDisabled(false)
}

function openAddSkinFileBrowser() {
	if (isSkinManagementReadOnly.value) return

	addSkinFileInput.value?.click()
}

async function onAddSkinFileInputChange(e: Event) {
	if (isSkinManagementReadOnly.value) return

	const files = (e.target as HTMLInputElement).files
	const file = files?.[0]

	if (!file) {
		return
	}

	await processSkinFileBuffer(await file.arrayBuffer())

	if (addSkinFileInput.value) {
		addSkinFileInput.value.value = ''
	}
}

function isSkinImagePath(path: string) {
	return path.toLowerCase().endsWith('.png')
}

function isSkinFileDrag(event: DragEvent) {
	const items = Array.from(event.dataTransfer?.items ?? [])
	const files = Array.from(event.dataTransfer?.files ?? [])

	return (
		items.some((item) => item.kind === 'file' && item.type === 'image/png') ||
		files.some((file) => file.type === 'image/png' || isSkinImagePath(file.name))
	)
}

function isPositionOverAddSkinButton(position: { x: number; y: number }) {
	// Only one of the two grids is ever mounted: an Ely.by account replaces the
	// Microsoft one outright.
	const element =
		skinSectionList.value?.getAddSkinButtonElement() ??
		elySkinSectionList.value?.getAddSkinButtonElement()

	if (!element) {
		return false
	}

	const { x, y } = position
	const rect = element.getBoundingClientRect()

	return x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom
}

/** Whichever grid is on screen owns the drag highlight on its add tile. */
function setAddSkinDragActive(active: boolean) {
	if (elyAccount.value) {
		isElyDragActive.value = active
	} else {
		isAddSkinButtonDragActive.value = active
	}
}

/** True while the visible grid cannot take a new skin right now. */
const isSkinDropBusy = computed(() =>
	elyAccount.value ? elyWearingId.value !== null : isSkinManagementReadOnly.value,
)

/**
 * The only drop path that works in the app.
 *
 * Tauri swallows OS file drops before the page sees them, so `dragover` and
 * `drop` on an element never carry the file — the webview reports the paths
 * through this event instead, and the backend reads the bytes. Both grids go
 * through here; only the destination differs.
 */
async function handleAddSkinNativeDragDrop(event: NativeDragDropEvent) {
	if (isSkinDropBusy.value) return

	if (event.type === 'leave') {
		isDraggingSkinFile.value = false
		setAddSkinDragActive(false)
		return
	}

	if (event.type === 'enter') {
		isDraggingSkinFile.value = event.paths.some(isSkinImagePath)
	}

	if (event.type === 'enter' || event.type === 'over') {
		setAddSkinDragActive(isDraggingSkinFile.value && isPositionOverAddSkinButton(event.position))
		return
	}

	const hasSkinPath = event.paths.some(isSkinImagePath)
	const shouldUpload =
		(isDraggingSkinFile.value || hasSkinPath) && isPositionOverAddSkinButton(event.position)

	isDraggingSkinFile.value = false
	setAddSkinDragActive(false)

	if (!shouldUpload) {
		return
	}

	const skinPath = event.paths.find(isSkinImagePath)

	if (!skinPath) {
		return
	}

	try {
		const data = await get_dragged_skin_data(skinPath)
		if (elyAccount.value) {
			await openElyAddDialog(data)
		} else {
			await processSkinFileBuffer(data)
		}
	} catch (error) {
		addNotification({
			title: formatMessage(messages.droppedFileErrorTitle),
			text: getErrorMessage(error) || formatMessage(messages.droppedFileErrorText),
			type: 'error',
		})
	}
}

function onAddSkinDragOver(event: DragEvent) {
	if (isSkinManagementReadOnly.value) return

	if (!isSkinFileDrag(event)) {
		return
	}

	isAddSkinButtonDragActive.value = true
}

function onAddSkinDragLeave() {
	if (isSkinManagementReadOnly.value) return

	isAddSkinButtonDragActive.value = false
}

async function onAddSkinDrop(event: DragEvent) {
	if (isSkinManagementReadOnly.value) return

	isAddSkinButtonDragActive.value = false

	const file = Array.from(event.dataTransfer?.files ?? []).find(
		(file) => file.type === 'image/png' || isSkinImagePath(file.name),
	)

	if (!file) {
		return
	}

	await processSkinFileBuffer(await file.arrayBuffer())
}

async function setupAddSkinDragDropListener() {
	try {
		const unlisten = await listenNativeDragDrop(handleAddSkinNativeDragDrop)

		if (isUnmounted) {
			unlisten()
			return
		}

		unlistenAddSkinDragDrop = unlisten
	} catch (error) {
		handleError(error as Error)
	}
}

async function processSkinFileBuffer(buffer: Uint8Array | ArrayBuffer) {
	if (isSkinManagementReadOnly.value) return

	const fakeEvent = new MouseEvent('click')
	const originalSkinTexUrl = `data:image/png;base64,` + arrayBufferToBase64(buffer)
	try {
		const skinTextureNormalized = await normalize_skin_texture(originalSkinTexUrl)
		const skinTexUrl: SkinTextureUrl = {
			original: originalSkinTexUrl,
			normalized: `data:image/png;base64,` + arrayBufferToBase64(skinTextureNormalized),
		}
		editSkinModal.value?.showNew(fakeEvent, skinTexUrl)
	} catch (error) {
		handleError(error as Error)
	}
}

async function loadInitialData() {
	// Resolve the current user first so loadSkins/loadCapes can skip the
	// Mojang API when no Microsoft account is active.
	await loadCurrentUser()
	await Promise.all([loadCapes(), loadSkins()])
}

watch(selectedSkin, () => {
	earsFeaturesEnabled.value = true
})

watch(
	() => yggdrasilAccount.value?.account_id,
	() => {
		void loadCapes()
		void loadSkins()
	},
)

watch(isSkinManagementReadOnly, (readOnly) => {
	if (readOnly) {
		isDraggingSkinFile.value = false
		isAddSkinButtonDragActive.value = false
	}
})

onMounted(() => {
	window.addEventListener('offline', onOffline)
	window.addEventListener('online', onOnline)
	// Kicked off after mount (rather than via a top-level await in setup) so a
	// hanging or rejected backend call can never stall <Suspense>, which would
	// otherwise leave the page stuck on the global loading bar and never render
	// the sign-in prompt for users without an active account.
	void loadInitialData()
	// Poll for account switches once per second. This is a deliberately cheap
	// fallback (a 1s delay to reflect an account change is imperceptible) that
	// avoids hammering the backend with a get_default_user IPC call 4×/second.
	userCheckInterval = window.setInterval(checkUserChanges, USER_CHECK_INTERVAL_MS)
	document.addEventListener('visibilitychange', onVisibilityChange)
	void setupAddSkinDragDropListener()
	void setupElySkinWindowListener()
	deleteLegacySkinPreviewStorage()
})

onUnmounted(() => {
	isUnmounted = true
	window.removeEventListener('offline', onOffline)
	window.removeEventListener('online', onOnline)
	document.removeEventListener('visibilitychange', onVisibilityChange)

	if (userCheckInterval !== null) {
		window.clearInterval(userCheckInterval)
	}

	if (pendingSkinRefreshTimeout !== null) {
		window.clearTimeout(pendingSkinRefreshTimeout)
		pendingSkinRefreshTimeout = null
	}

	if (unlistenElySkinWindow) {
		unlistenElySkinWindow()
		unlistenElySkinWindow = null
	}

	if (unlistenAddSkinDragDrop) {
		unlistenAddSkinDragDrop()
		unlistenAddSkinDragDrop = null
	}
})

function onOffline() {
	offline.value = true
}

function onOnline() {
	offline.value = false
	void authServerQuery.refetch()
}

function onVisibilityChange() {
	if (!document.hidden) {
		void checkUserChanges()
	}
}

async function checkUserChanges() {
	if (document.hidden) return
	try {
		const defaultId = await get_default_user()
		if (defaultId !== currentUserId.value) {
			await minecraftAccounts.value?.refreshValues()
			await loadCurrentUser()
			await loadCapes()
			await loadSkins()
		}
	} catch (error) {
		if (currentUser.value && error instanceof Error) {
			handleError(error)
		}
	}
}
</script>

<template>
	<EditSkinModal
		ref="editSkinModal"
		:capes="capes"
		:demo="!canManageBuiltInSkins"
		:hide-capes="!!yggdrasilAccount"
		@saved="onSkinSaved"
		@deleted="() => loadSkins()"
	/>
	<input
		ref="addSkinFileInput"
		type="file"
		accept="image/png"
		class="hidden"
		@change="onAddSkinFileInputChange"
	/>
	<input
		ref="elyUploadInput"
		type="file"
		accept="image/png"
		class="hidden"
		@change="onElyUploadChange"
	/>
	<NoctrinthElySkinModal
		ref="elyEditModal"
		:saving="elyEditSaving"
		@save="saveElyEdit"
		@add="addElySkin"
		@upload="openElyUpload"
	/>
	<ConfirmModal
		ref="deleteSkinModal"
		:title="formatMessage(messages.deleteSkinTitle)"
		:description="formatMessage(messages.deleteSkinDescription)"
		:proceed-label="formatMessage(commonMessages.deleteLabel)"
		@proceed="deleteSkin"
	/>

	<div
		v-if="!elyAccount"
		class="skin-layout box-border grow p-4"
		:class="{ 'pb-40': !canManageBuiltInSkins }"
	>
		<div class="sticky top-6 self-start p-2 pt-0">
			<h1 class="m-0 text-2xl font-bold flex items-center gap-2">
				{{ formatMessage(appMessages.skinSelectorLabel) }}
			</h1>
			<div
				class="ml-5 mt-4 flex h-[calc(80vh-1rem)] items-center justify-center max-[700px]:h-[calc(50vh-1rem)]"
			>
				<SkinPreviewRenderer
					:cape-src="capeTexture"
					:texture-src="skinTexture || ''"
					:ears-texture-src="selectedSkin?.texture"
					:ears-loader="getSkinEars"
					:variant="skinVariant"
					:nametag="skinNametag"
					:initial-rotation="Math.PI / 8"
					:ears-enabled="earsFeaturesEnabled"
					@ears-features-detected="selectedSkinHasEarsFeatures = $event"
				>
					<template
						v-if="!yggdrasilAccount && !hasPendingSkinChange && offlineAccount && offlineCape"
						#nametag-badge
					>
						<Transition name="nm-pop" appear>
							<span
								class="rounded-full border border-solid border-surface-5 bg-surface-3 px-3 py-1 text-sm font-medium text-secondary"
							>
								{{
									formatMessage(messages.capeFrom, {
										source: CAPE_SOURCE_NAMES[offlineCape.source],
									})
								}}
							</span>
						</Transition>
					</template>
					<template v-else-if="hasPendingSkinChange" #nametag-badge>
						<div
							class="flex items-center justify-center gap-1.5 rounded-full border border-solid border-brand-blue bg-bg-blue px-3 py-1 text-base font-semibold leading-6 text-brand-blue"
						>
							<EyeIcon class="size-5 shrink-0" />
							{{ formatMessage(messages.previewingBadge) }}
						</div>
					</template>
					<template #subtitle>
						<div
							class="skin-preview-subtitle flex w-full flex-col items-center gap-6"
							:class="{ 'has-ears-features': selectedSkinHasEarsFeatures }"
						>
							<div
								v-if="hasPendingSkinChange"
								class="skin-preview-actions flex w-full items-center justify-center gap-1.5"
								:class="selectedSkinHasEarsFeatures ? 'flex-nowrap' : 'flex-wrap'"
							>
								<Button
									v-tooltip="
										selectedSkinHasEarsFeatures
											? formatMessage(commonMessages.resetButton)
											: undefined
									"
									type="base"
									size="lg"
									class="skin-preview-action-button"
									:disabled="isApplyingSkin || isSkinManagementReadOnly"
									:aria-label="formatMessage(commonMessages.resetButton)"
									@click="resetSelectedSkin"
								>
									<RotateCounterClockwiseIcon />
									<span class="skin-preview-action-label">
										{{ formatMessage(commonMessages.resetButton) }}
									</span>
								</Button>
								<Button
									v-tooltip="
										!canManageBuiltInSkins
											? formatMessage(messages.demoApplyTooltip)
											: selectedSkinHasEarsFeatures
												? formatMessage(messages.applyButton)
												: undefined
									"
									type="colored"
									color="brand"
									size="lg"
									class="skin-preview-action-button"
									:disabled="!canManageBuiltInSkins || isApplyingSkin || isSkinManagementReadOnly"
									:aria-label="formatMessage(messages.applyButton)"
									@click="applySelectedSkin"
								>
									<SpinnerIcon v-if="isApplyingSkin" class="animate-spin" />
									<CheckIcon v-else />
									<span class="skin-preview-action-label">
										{{ formatMessage(messages.applyButton) }}
									</span>
								</Button>
							</div>
							<Button
								v-else
								type="base"
								size="lg"
								:disabled="!canEditSelectedSkin || isSkinManagementReadOnly"
								@click="(e: MouseEvent) => selectedSkin && editSkinModal?.show(e, selectedSkin)"
							>
								<EditIcon />
								{{ formatMessage(messages.editSkinButton) }}
							</Button>

							<div
								v-if="selectedSkinHasEarsFeatures"
								class="ears-feature-notice box-border flex w-full max-w-[340px] items-center justify-center gap-1.5 px-2"
							>
								<div class="ears-feature-copy flex min-w-0 flex-1 items-center gap-1.5">
									<img
										:src="EarsModIcon"
										alt=""
										class="size-10 shrink-0 rounded-[7px] border border-solid border-surface-5 object-cover"
									/>
									<p
										class="ears-feature-description m-0 min-w-0 flex-1 text-sm font-medium leading-5 text-primary"
									>
										{{ earsFeatureNoticeParts.before
										}}<router-link
											v-if="earsFeatureNoticeParts.hasEarsLink"
											to="/project/mfzaZK3Z"
											class="text-inherit underline"
											>Ears</router-link
										>{{ earsFeatureNoticeParts.after }}
									</p>
									<router-link
										to="/project/mfzaZK3Z"
										class="ears-feature-compact-label hidden min-w-0 flex-1 text-sm font-medium leading-5 text-primary underline"
										>Ears</router-link
									>
								</div>
								<Button
									type="outlined"
									size="lg"
									class="ears-feature-toggle-button shadow-md"
									:aria-pressed="earsFeaturesEnabled"
									:aria-label="
										formatMessage(
											earsFeaturesEnabled
												? messages.toggleEarsFeaturesOff
												: messages.toggleEarsFeaturesOn,
										)
									"
									@click="earsFeaturesEnabled = !earsFeaturesEnabled"
								>
									{{
										formatMessage(
											earsFeaturesEnabled
												? messages.toggleEarsFeaturesOff
												: messages.toggleEarsFeaturesOn,
										)
									}}
								</Button>
								<Toggle
									v-model="earsFeaturesEnabled"
									v-tooltip="
										formatMessage(
											earsFeaturesEnabled
												? messages.toggleEarsFeaturesOff
												: messages.toggleEarsFeaturesOn,
										)
									"
									small
									class="ears-feature-toggle-switch"
								/>
							</div>
						</div>
					</template>
				</SkinPreviewRenderer>
			</div>
		</div>

		<!--
			Breathing room around the virtual list so the per-tile selection
			border + focus outline (outline-2 + offset-2 = 4px outside the
			element) don't get clipped by the grid edge or the WebView's
			overlay scrollbar — which sits ON TOP of the right padding and
			would otherwise eat into our 4px focus ring.
		-->
		<div class="pt-3 px-3 pb-3">
			<VirtualSkinSectionList
				ref="skinSectionList"
				:saved-skins="savedSkins"
				:default-skin-sections="defaultSkinSections"
				:capes="capes"
				:is-skin-selected="isSkinSelected"
				:is-skin-active="isSkinActive"
				:is-add-skin-button-drag-active="isAddSkinButtonDragActive"
				:read-only="isSkinManagementReadOnly"
				@select="changeSkin"
				@edit="(skin, event) => editSkinModal?.show(event, skin)"
				@delete="confirmDeleteSkin"
				@reorder-saved-skins="reorderSavedSkins"
				@add-skin="openAddSkinFileBrowser"
				@add-skin-dragenter="onAddSkinDragOver"
				@add-skin-dragover="onAddSkinDragOver"
				@add-skin-dragleave="onAddSkinDragLeave"
				@add-skin-drop="onAddSkinDrop"
			>
				<template v-if="yggdrasilAccount" #saved-actions>
					<div class="ml-auto flex flex-wrap items-center justify-end gap-2">
						<Button :loading="isFetchingYggdrasilTextures" @click="refreshYggdrasilSkins">
							<UpdatedIcon :class="{ 'animate-spin': isFetchingYggdrasilTextures }" />
							{{ formatMessage(messages.refreshPreviewButton) }}
						</Button>
					</div>
				</template>
			</VirtualSkinSectionList>
		</div>
	</div>

	<div v-else class="skin-layout box-border min-h-full p-4">
		<div class="sticky top-6 self-start p-2 pt-0">
			<h1 class="m-0 text-2xl font-bold flex items-center gap-2">
				{{ formatMessage(messages.elySkinsPageTitle) }}
			</h1>
			<p v-if="elySkinIsFallback" class="m-0 mt-2 text-sm text-secondary">
				{{ formatMessage(messages.elySkinsDefaultNotice) }}
			</p>
			<!--
				The explicit height matters: the renderer's auto-fit needs a
				non-zero container, otherwise it never resolves and the preview
				is stuck on its loading state forever.
			-->
			<div
				class="ml-5 mt-4 flex h-[calc(80vh-1rem)] items-center justify-center max-[700px]:h-[calc(50vh-1rem)]"
			>
				<SkinPreviewRenderer
					:texture-src="elyPreviewTexture"
					:variant="elyPreviewVariant"
					:cape-src="elyCapeTexture"
					:nametag="appSettings.hideNametagSkinsPage ? undefined : elyAccount.profile.name"
					:initial-rotation="Math.PI / 8"
				>
					<template v-if="elyHasPendingChange" #nametag-badge>
						<div
							class="flex items-center justify-center gap-1.5 rounded-full border border-solid border-brand-blue bg-bg-blue px-3 py-1 text-base font-semibold leading-6 text-brand-blue"
						>
							<EyeIcon class="size-5 shrink-0" />
							{{ formatMessage(messages.previewingBadge) }}
						</div>
					</template>
					<template #subtitle>
						<div
							v-if="elyHasPendingChange"
							class="flex w-full flex-wrap items-center justify-center gap-1.5"
						>
							<Button type="base" size="lg" :disabled="elyWearingId !== null" @click="resetElySkin">
								<RotateCounterClockwiseIcon />
								{{ formatMessage(commonMessages.resetButton) }}
							</Button>
							<Button
								type="colored"
								color="brand"
								size="lg"
								:disabled="elyWearingId !== null"
								@click="applyPendingElySkin"
							>
								<SpinnerIcon v-if="elyWearingId !== null" class="animate-spin" />
								<CheckIcon v-else />
								{{ formatMessage(messages.applyButton) }}
							</Button>
						</div>
					</template>
				</SkinPreviewRenderer>
			</div>
		</div>

		<div class="pt-3 px-3 pb-3">
			<section class="flex flex-col gap-4">
				<VirtualSkinSectionList
					ref="elySkinSectionList"
					:saved-skins="elySkinsAsSkins"
					:default-skin-sections="[]"
					:capes="[]"
					:is-skin-selected="isElySkinSelected"
					:is-skin-active="isElySkinActive"
					:is-add-skin-button-drag-active="isElyDragActive"
					:read-only="elyWearingId !== null"
					@select="requestElySkin"
					@edit="openElyEdit"
					@delete="deleteElySkin"
					@add-skin="openElyUpload"
					@add-skin-dragenter="onElyDragOver"
					@add-skin-dragover="onElyDragOver"
					@add-skin-dragleave="onElyDragLeave"
					@add-skin-drop="onElyDrop"
				>
					<template #saved-actions>
						<div class="ml-auto flex flex-wrap items-center justify-end gap-2">
							<Button :loading="elySkinsLoading" @click="refreshElySkin">
								<UpdatedIcon :class="{ 'animate-spin': elySkinsLoading }" />
								{{ formatMessage(messages.refreshPreviewButton) }}
							</Button>
							<Button type="colored" color="brand" @click="openElySkinPage">
								<ExternalIcon />
								{{ formatMessage(messages.elySkinsChangeButton) }}
							</Button>
						</div>
					</template>
					<template v-if="!elySkinsLoading && !elySkins.length" #saved-summary>
						<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.elyMySkinsEmpty) }}</p>
					</template>
				</VirtualSkinSectionList>
			</section>
		</div>
	</div>

	<Transition name="nm-rise">
		<div
			v-if="userLoaded && !currentUser && !elyAccount && !yggdrasilAccount && !demoBannerDismissed"
			class="sticky w-full bottom-0 z-20 p-4 pt-0"
		>
			<div
				class="card-surface mx-auto flex w-full max-w-5xl items-center justify-between gap-3 rounded-[20px] border-surface-5 bg-surface-3 p-4"
			>
				<div class="flex min-w-0 grow items-start gap-3">
					<InfoIcon class="size-6 shrink-0 text-blue" />
					<div class="flex min-w-0 flex-col gap-1">
						<p class="m-0 text-lg font-semibold leading-6 text-contrast">
							{{ formatMessage(messages.demoTitle) }}
						</p>
						<p class="m-0 text-base leading-6 text-primary">
							{{ formatMessage(messages.demoDescription) }}
						</p>
					</div>
				</div>
				<div class="flex shrink-0 items-center gap-2">
					<Button
						v-show="minecraftAccounts"
						type="colored"
						color="brand"
						:disabled="minecraftAccounts?.loginDisabled"
						@click="login"
					>
						<SpinnerIcon v-if="minecraftAccounts?.loginDisabled" class="animate-spin" />
						<WindowsIcon v-else />
						{{ formatMessage(messages.signInButton) }}
					</Button>
					<IconButton
						v-tooltip="formatMessage(commonMessages.closeButton)"
						type="quiet"
						:label="formatMessage(commonMessages.closeButton)"
						@click="demoBannerDismissed = true"
					>
						<XIcon />
					</IconButton>
				</div>
			</div>
		</div>
	</Transition>
</template>

<style lang="scss" scoped>
.skin-preview-subtitle {
	container-type: inline-size;
}

.ears-feature-toggle-switch {
	display: none;
}

@container (max-width: 300px) {
	.skin-preview-subtitle {
		gap: 0.75rem;
	}

	.has-ears-features .skin-preview-action-button {
		padding-left: 0 !important;
		padding-right: 0 !important;
		width: 2.5rem;
	}

	.has-ears-features .skin-preview-action-label {
		display: none;
	}

	.ears-feature-toggle-button {
		display: none !important;
	}

	.ears-feature-notice {
		padding-left: 0;
		padding-right: 0;
	}

	.ears-feature-description {
		display: none;
	}

	.ears-feature-compact-label {
		display: block;
	}

	.ears-feature-toggle-switch {
		display: inline-flex;
	}
}

.skin-layout {
	display: grid;
	grid-template-columns: minmax(0, 1fr) minmax(0, 2.5fr);
	gap: 2.5rem;

	@media (max-width: 700px) {
		grid-template-columns: 1fr;
	}
}
</style>
