<script lang="ts">
  import * as Select from '@poodle64/ui/select';

  interface Props {
    id: string;
    value: string;
    options: { value: string; label: string }[];
    onchange: (value: string) => void;
    placeholder?: string;
  }

  let { id, value, options, onchange, placeholder }: Props = $props();
</script>

<Select.Root type="single" {value} onValueChange={(next) => next && onchange(next)}>
  <Select.Trigger {id} size="sm">{options.find((o) => o.value === value)?.label ?? placeholder}</Select.Trigger>
  <Select.Content>
    {#each options as option (option.value)}
      <Select.Item value={option.value}>{option.label}</Select.Item>
    {/each}
  </Select.Content>
</Select.Root>
