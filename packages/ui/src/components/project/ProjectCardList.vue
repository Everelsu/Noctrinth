<script setup lang="ts">
withDefaults(
	defineProps<{
		layout?: 'list' | 'grid' | 'gallery'
	}>(),
	{
		layout: 'list',
	},
)
</script>
<template>
	<div
		class="project-card-list gap-3"
		:class="{
			'flex flex-col': layout === 'list',
			'grid grid-project-list': layout === 'grid' || layout === 'gallery',
		}"
		role="list"
	>
		<slot />
	</div>
</template>
<style scoped>
.project-card-list > :deep(*) {
	content-visibility: auto;
	contain-intrinsic-size: auto 128px;
}

.grid-project-list {
	display: grid;
	grid-template-columns: repeat(auto-fill, minmax(350px, 1fr));
}

.grid-project-list > :deep(*) {
	contain-intrinsic-size: auto 340px;
}
</style>
