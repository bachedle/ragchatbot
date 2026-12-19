# Deploy

Three pieces: backend on Render, database on Neon, frontend on Vercel.

## 1. Database: Neon
- Create a project at neon.tech and copy the connection string (`postgres://...`).
- Free tier suspends when idle, so the first request after a pause is slow.

## 2. Backend: Render
- New Web Service, connect this GitHub repo, runtime Docker.
- Environment variables:
  - `DATABASE_URL` = the Neon connection string (required, the app exits without it)
  - `FRONTEND_ORIGIN` = the Vercel URL (e.g. `https://ragchatbot.vercel.app`)
  - `HACOM_POS_TOKEN` = optional, for POS lookup
  - `MODEL_PROVIDER` = optional, defaults to `lexical`
- Free plan sleeps when idle (about a minute to wake) and has 512 MB RAM, so PDF
  conversion may fail; the app still returns the original documents.
- Settings: turn **auto-deploy off** (GitHub Actions deploys instead) and create a
  **Deploy Hook**. Save its URL as the GitHub secret `RENDER_DEPLOY_HOOK_URL`.
- Rollback: Deploys tab, roll back to the previous deploy.

## 3. Frontend: Vercel
- Import the repo, set root directory `frontend`, framework Vite.
- Environment variable: `VITE_API_BASE_URL` = the Render URL.
- Vercel deploys on every push; preview URLs cannot call the API (CORS allows
  only `FRONTEND_ORIGIN`, localhost and the browser extension).

## 4. GitHub
- Settings, Environments, `production`: add yourself as a required reviewer.
- Secret `RENDER_DEPLOY_HOOK_URL`.
- `.github/workflows/ci.yml` runs on pull requests; `deploy.yml` runs on `main`
  and waits for the approval before triggering Render.
