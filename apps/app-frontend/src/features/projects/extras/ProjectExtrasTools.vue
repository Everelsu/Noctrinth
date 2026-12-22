<template>
	<div v-if="hasAnyTool" class="flex flex-col" :class="browse ? 'gap-2' : 'gap-3'">
		<h3 v-if="browse" :class="SIDEBAR_HEADING_CLASS">
			{{ formatMessage(messages.title) }}
		</h3>
		<h2 v-else class="m-0 text-lg font-semibold leading-none text-contrast">
			{{ formatMessage(messages.title) }}
		</h2>
		<div class="flex flex-col gap-3 font-semibold" :class="browse ? 'text-sm' : ''">
			<a
				v-if="!isCurseforge"
				:href="modfolioUrl"
				target="_blank"
				rel="noopener nofollow ugc"
				class="flex w-fit max-w-full items-center gap-2 leading-[1.2] text-primary no-underline hover:underline"
			>
				<CodeIcon aria-hidden="true" class="size-4 shrink-0" />
				<span class="truncate">{{ formatMessage(messages.generateEmbed) }}</span>
				<ExternalIcon aria-hidden="true" class="external-icon size-3.5 shrink-0" />
			</a>

			<button
				v-if="projectSlug"
				type="button"
				class="flex w-fit max-w-full cursor-pointer items-center gap-2 border-0 bg-transparent p-0 text-left font-semibold leading-[1.2] text-primary hover:underline [font:inherit]"
				@click="copyInstallCommand"
			>
				<TerminalSquareIcon aria-hidden="true" class="size-4 shrink-0" />
				<span class="truncate">
					{{ copied ? formatMessage(messages.copied) : formatMessage(messages.copyPackwiz) }}
				</span>
				<CheckIcon v-if="copied" aria-hidden="true" class="size-3.5 shrink-0 text-brand" />
				<CopyIcon v-else aria-hidden="true" class="size-3.5 shrink-0 text-secondary" />
			</button>

			<a
				v-if="slicerUrl"
				:href="slicerUrl"
				target="_blank"
				rel="noopener nofollow ugc"
				class="flex w-fit max-w-full items-center gap-2 leading-[1.2] text-primary no-underline hover:underline"
			>
				<CoffeeIcon aria-hidden="true" class="size-4 shrink-0" />
				<span class="truncate">{{ formatMessage(messages.decompileSlicer) }}</span>
				<ExternalIcon aria-hidden="true" class="external-icon size-3.5 shrink-0" />
			</a>
		</div>
	</div>
</template>

<script setup lang="ts">
import {
	CheckIcon,
	CodeIcon,
	CoffeeIcon,
	CopyIcon,
	ExternalIcon,
	TerminalSquareIcon,
} from '@modrinth/assets'
import { defineMessages, type ProjectSidebarVariant, useVIntl } from '@modrinth/ui'
import { computed, ref } from 'vue'

import { buildSlicerUrl } from './external-apis'
import { SIDEBAR_HEADING_CLASS } from './sidebar-layout'

const props = defineProps<{
	projectSlug: string
	projectType: string
	latestJarUrl?: string | null
	platform?: 'modrinth' | 'curseforge'
	variant?: ProjectSidebarVariant
}>()

const { formatMessage } = useVIntl()
const browse = computed(() => props.variant === 'browse')
const isCurseforge = computed(() => props.platform === 'curseforge')

const messages = defineMessages({
	title: { id: 'app.project.extras.tools.title', defaultMessage: 'Tools' },
	generateEmbed: {
		id: 'app.project.extras.tools.generate-embed',
		defaultMessage: 'Generate embed',
	},
	copyPackwiz: {
		id: 'app.project.extras.tools.copy-packwiz',
		defaultMessage: 'Copy packwiz command',
	},
	copied: { id: 'app.project.extras.tools.copied', defaultMessage: 'Copied!' },
	decompileSlicer: {
		id: 'app.project.extras.tools.decompile-slicer',
		defaultMessage: 'Decompile with slicer',
	},
})

const pageUrl = computed(() => `https://modrinth.com/${props.projectType}/${props.projectSlug}`)
const modfolioUrl = computed(
	() => `https://modfolio.creeperkatze.dev/?url=${encodeURIComponent(pageUrl.value)}`,
)
const slicerUrl = computed(() =>
	props.projectType === 'modpack' ? null : buildSlicerUrl(props.latestJarUrl),
)
const hasAnyTool = computed(() => !isCurseforge.value || !!props.projectSlug || !!slicerUrl.value)

const copied = ref(false)
let copyTimer: ReturnType<typeof setTimeout> | null = null

async function copyInstallCommand() {
	if (!props.projectSlug) return
	const cmd = isCurseforge.value
		? `packwiz cf add ${props.projectSlug}`
		: `packwiz mr add ${props.projectSlug}`
	await navigator.clipboard.writeText(cmd)
	copied.value = true
	if (copyTimer) clearTimeout(copyTimer)
	copyTimer = setTimeout(() => {
		copied.value = false
	}, 1500)
}
</script>
