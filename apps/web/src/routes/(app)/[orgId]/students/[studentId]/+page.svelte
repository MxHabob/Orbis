<script lang="ts">
import * as m from "$lib/paraglide/messages";
import { page } from "$app/state";
import StudentDetails from "$lib/features/students/student-details.svelte";

const orgId = $derived(page.params.orgId || "");
const studentId = $derived(page.params.studentId || "");
</script>

<svelte:head>
  <title>{m.common_breadcrumb_student_profile()}</title>
</svelte:head>

<div class="h-full w-full min-h-0 flex-1">
  <StudentDetails {orgId} {studentId} />
</div>
