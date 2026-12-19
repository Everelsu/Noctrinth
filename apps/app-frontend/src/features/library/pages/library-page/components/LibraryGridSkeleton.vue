<script setup lang="ts">
import { useAppSettings } from '@/composables/use-app-settings'

import LibraryGrid from './LibraryGrid.vue'

const settings = useAppSettings()
</script>

<template>
	<LibraryGrid :compact="settings.compactInstanceCards" aria-hidden="true">
		<div
			v-for="card in 8"
			:key="card"
			class="card-surface flex min-w-0 items-center shadow-none"
			:class="
				settings.compactInstanceCards
					? 'gap-2.5 rounded-xl p-2.5'
					: 'flex-col gap-3 rounded-[20px] p-3'
			"
		>
			<div
				class="shrink-0 bg-surface-4"
				:class="
					settings.compactInstanceCards ? 'size-10 rounded-lg' : 'aspect-square w-full rounded-2xl'
				"
			/>
			<div class="flex w-full min-w-0 flex-col gap-1">
				<div class="h-5 w-4/5 rounded bg-surface-4" />
				<div class="h-[18px] w-3/5 rounded bg-surface-4/75" />
			</div>
		</div>
	</LibraryGrid>
</template>
