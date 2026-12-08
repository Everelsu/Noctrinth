<script setup lang="ts">
import { Avatar } from '@modrinth/ui'
import { ref, watch } from 'vue'

import { generatePlayerHeadBlob } from '@/helpers/rendering/player-head'
import type { YggdrasilAccount } from '@/platform/app-lib/yggdrasil/commands'

import { useYggdrasilTextures } from './use-yggdrasil-textures'

const props = defineProps<{ account: YggdrasilAccount; fallback: string }>()
const { data: textures } = useYggdrasilTextures(() => props.account)
const head = ref<string>()

watch(
	() => textures.value?.skin,
	async (skin, _, onCleanup) => {
		if (!skin) return
		let cancelled = false
		let objectUrl: string | undefined
		onCleanup(() => {
			cancelled = true
			if (objectUrl) URL.revokeObjectURL(objectUrl)
			head.value = undefined
		})
		try {
			const blob = await generatePlayerHeadBlob(skin)
			if (cancelled) return
			objectUrl = URL.createObjectURL(blob)
			head.value = objectUrl
		} catch (error) {
			if (!cancelled) console.warn('Failed to render the Yggdrasil head', error)
		}
	},
	{ immediate: true },
)
</script>

<template>
	<Avatar :src="head ?? fallback" />
</template>
