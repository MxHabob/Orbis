<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { page } from "$app/state";
import StudentGrades from "$lib/features/students/student-grades.svelte";

const orgId = $derived(page.params.orgId || "");
const studentId = $derived(page.params.studentId || "");
</script>

<svelte:head>
  <title>{m.students_detail_tab_grades()}</title>
</svelte:head>

<div class="h-full w-full min-h-0 flex-1">
  <StudentGrades {orgId} {studentId} />
</div>
