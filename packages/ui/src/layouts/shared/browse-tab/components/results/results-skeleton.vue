<script setup lang="ts">
import ProjectCard from '#ui/components/project/card/ProjectCard.vue'
import ProjectCardList from '#ui/components/project/ProjectCardList.vue'

defineProps<{ layout: 'list' | 'grid'; showActions: boolean }>()
</script>

<template>
	<ProjectCardList :layout="layout" aria-hidden="true">
		<ProjectCard v-for="card in 6" :key="card" :layout="layout" title="" placeholder no-shadow>
			<template v-if="showActions" #actions>
				<div class="h-9 w-28 max-w-full rounded-xl bg-surface-5/80" />
			</template>
		</ProjectCard>
	</ProjectCardList>
</template>
