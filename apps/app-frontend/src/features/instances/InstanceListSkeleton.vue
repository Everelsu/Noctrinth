<script setup lang="ts">
defineProps<{ variant: 'content' | 'files' | 'worlds' }>()
</script>

<template>
	<div class="flex flex-col gap-3" aria-hidden="true">
		<div class="flex items-center justify-between gap-3">
			<div class="h-10 w-64 max-w-[60%] rounded-xl bg-surface-3" />
			<div class="h-10 w-24 rounded-xl bg-surface-3" />
		</div>
		<div
			class="flex flex-col"
			:class="
				variant === 'worlds'
					? 'gap-2'
					: 'overflow-hidden rounded-[20px] border border-surface-4 bg-surface-2'
			"
		>
			<div v-if="variant !== 'worlds'" class="flex h-12 items-center bg-surface-3 px-3">
				<div class="h-4 w-24 rounded bg-surface-4" />
			</div>
			<div
				v-for="row in 5"
				:key="row"
				class="flex items-center gap-3 px-3"
				:class="{
					'card-surface min-h-20 shadow-none': variant === 'worlds',
					'h-[74px] border-0 border-t border-surface-4': variant === 'content',
					'h-[61px] border-0 border-t border-surface-4': variant === 'files',
				}"
			>
				<div
					class="shrink-0 rounded-lg bg-surface-4"
					:class="variant === 'files' ? 'size-6' : 'size-12'"
				/>
				<div class="flex min-w-0 flex-1 flex-col gap-2">
					<div class="h-4 w-48 max-w-full rounded bg-surface-4" />
					<div v-if="variant !== 'files'" class="h-3 w-28 max-w-[80%] rounded bg-surface-4/75" />
				</div>
				<div class="h-5 w-16 shrink-0 rounded bg-surface-4/75" />
			</div>
		</div>
	</div>
</template>
