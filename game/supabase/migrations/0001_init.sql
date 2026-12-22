-- Profiles, level progress and a public leaderboard.
-- All writes to progress go through submit_level(), which keeps the best result.

create table public.profiles (
  id uuid primary key references auth.users (id) on delete cascade,
  display_name text not null default 'Traveller'
    check (char_length(display_name) between 2 and 24),
  created_at timestamptz not null default now()
);

create table public.level_progress (
  user_id uuid not null references public.profiles (id) on delete cascade,
  level_id text not null check (level_id ~ '^c[1-9]-l[1-9][0-9]?$'),
  stars smallint not null check (stars between 1 and 3),
  best_time_ms integer not null check (best_time_ms > 1000),
  will_left smallint not null default 0 check (will_left between 0 and 1000),
  updated_at timestamptz not null default now(),
  primary key (user_id, level_id)
);

alter table public.profiles enable row level security;
alter table public.level_progress enable row level security;

create policy "read own profile" on public.profiles
  for select to authenticated using (id = (select auth.uid()));
create policy "rename own profile" on public.profiles
  for update to authenticated
  using (id = (select auth.uid())) with check (id = (select auth.uid()));
create policy "read own progress" on public.level_progress
  for select to authenticated using (user_id = (select auth.uid()));

revoke all on public.profiles, public.level_progress from anon, authenticated;
grant select on public.profiles, public.level_progress to authenticated;
grant update (display_name) on public.profiles to authenticated;

-- A profile for every new user, anonymous users included.
create function public.handle_new_user() returns trigger
language plpgsql security definer set search_path = '' as $$
begin
  insert into public.profiles (id) values (new.id);
  return new;
end $$;
revoke execute on function public.handle_new_user() from public, anon, authenticated;
create trigger on_auth_user_created after insert on auth.users
  for each row execute function public.handle_new_user();

create function public.submit_level(
  p_level_id text, p_stars smallint, p_time_ms integer, p_will_left smallint
) returns void
language plpgsql security definer set search_path = '' as $$
begin
  if auth.uid() is null then
    raise exception 'not signed in';
  end if;
  insert into public.level_progress as lp (user_id, level_id, stars, best_time_ms, will_left)
  values (auth.uid(), p_level_id, p_stars, p_time_ms, p_will_left)
  on conflict (user_id, level_id) do update set
    stars = greatest(lp.stars, excluded.stars),
    best_time_ms = least(lp.best_time_ms, excluded.best_time_ms),
    will_left = greatest(lp.will_left, excluded.will_left),
    updated_at = now();
end $$;
revoke execute on function public.submit_level(text, smallint, integer, smallint) from public, anon;
grant execute on function public.submit_level(text, smallint, integer, smallint) to authenticated;

-- Runs with its owner's rights on purpose: it exposes names and totals only.
create view public.leaderboard as
  select p.display_name, sum(lp.stars)::int as stars, count(*)::int as levels
  from public.level_progress lp join public.profiles p on p.id = lp.user_id
  group by p.id, p.display_name;
revoke all on public.leaderboard from anon, authenticated;
grant select on public.leaderboard to authenticated;
