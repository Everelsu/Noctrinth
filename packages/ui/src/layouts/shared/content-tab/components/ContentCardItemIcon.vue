<script setup lang="ts">
import { useQuery } from '@tanstack/vue-query'
import { computed, onScopeDispose, ref, useTemplateRef, watch } from 'vue'

import Avatar from '#ui/components/base/Avatar.vue'
import { useVisibleOnce } from '#ui/composables/visible-once'

import type { ContentCardEmbeddedIcon } from '../types'

const props = defineProps<{
	src?: string | null
	fallbackUrl?: string | null
	embeddedIcon?: ContentCardEmbeddedIcon
	alt: string
	tintBy?: string
}>()

const icon = useTemplateRef<HTMLElement>('icon')
const seen = useVisibleOnce(icon)
const queryKey = computed(
	() => props.embeddedIcon?.queryKey ?? (['content', 'embedded-icon', 'disabled'] as const),
)

const embeddedIconQuery = useQuery({
	queryKey,
	queryFn: () => {
		if (!props.embeddedIcon) throw new Error('Missing embedded icon request')
		return props.embeddedIcon.queryFn()
	},
	enabled: computed(() => seen.value && !props.src && props.embeddedIcon !== undefined),
	staleTime: Infinity,
})

const embeddedIconUrl = ref<string>()
let pendingIconUrl: string | undefined
let validationId = 0

watch(
	() => (seen.value && !props.src ? embeddedIconQuery.data.value : undefined),
	(blob) => {
		validationId += 1
		const currentValidationId = validationId
		if (embeddedIconUrl.value) URL.revokeObjectURL(embeddedIconUrl.value)
		if (pendingIconUrl) URL.revokeObjectURL(pendingIconUrl)
		embeddedIconUrl.value = undefined
		pendingIconUrl = undefined
		if (!blob) return

		const candidateUrl = URL.createObjectURL(blob)
		pendingIconUrl = candidateUrl
		const image = new Image()
		image.onload = () => {
			if (currentValidationId !== validationId) return
			pendingIconUrl = undefined
			embeddedIconUrl.value = candidateUrl
		}
		image.onerror = () => {
			if (currentValidationId !== validationId) return
			pendingIconUrl = undefined
			URL.revokeObjectURL(candidateUrl)
		}
		image.src = candidateUrl
	},
	{ immediate: true },
)

onScopeDispose(() => {
	validationId += 1
	if (embeddedIconUrl.value) URL.revokeObjectURL(embeddedIconUrl.value)
	if (pendingIconUrl) URL.revokeObjectURL(pendingIconUrl)
})

const resolvedSrc = computed(
	() =>
		props.src ??
		embeddedIconUrl.value ??
		props.embeddedIcon?.fallbackUrl ??
		props.fallbackUrl ??
		undefined,
)
</script>

<template>
	<span ref="icon" class="inline-flex size-12 shrink-0">
		<Avatar
			:src="resolvedSrc"
			:alt="alt"
			:tint-by="tintBy"
			size="3rem"
			loading="lazy"
			no-shadow
			class="!rounded-[14px] !outline-white/10"
		/>
	</span>
</template>
