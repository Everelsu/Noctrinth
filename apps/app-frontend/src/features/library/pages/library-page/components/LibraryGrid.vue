<script setup lang="ts">
defineProps<{ compact: boolean }>()
</script>

<template>
	<section class="instance-grid grid gap-3" :class="{ 'instance-grid-compact': compact }">
		<slot />
	</section>
</template>

<style scoped>
.instance-grid {
	grid-template-columns: repeat(auto-fill, minmax(min(100%, 8rem), 1fr));
}

@media (min-width: 1280px) {
	.instance-grid {
		grid-template-columns: repeat(auto-fill, minmax(min(100%, 10rem), 1fr));
	}
}

.instance-grid.instance-grid-compact {
	grid-template-columns: repeat(auto-fill, min(100%, 18rem));
}
</style>
