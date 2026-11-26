# ARCHIVE X — Classified Case Management System

> *"Some things are not meant to be discovered."*
>
> **Aviso académico:** `ARCHIVE X` es un proyecto ficticio desarrollado con fines estrictamente académicos. Todos los expedientes, organizaciones, ubicaciones, códigos y testimonios incluidos son ficticios.

---

## Descripción y Objetivo

**ARCHIVE X** es una aplicación web monolítica renderizada desde el servidor (SSR) en **Rust** que simula un archivo digital confidencial de expedientes de misterios, anomalías y fenómenos inexplicables (`ANOMALY INVESTIGATION DIVISION`).

El proyecto demuestra la construcción de un sistema completo de cero a producción en un stack moderno de Rust (`Axum` + `Tokio` + `Askama` + `SQLx` + `PostgreSQL`), con identidad visual oscura y cinematográfica diseñada en CSS puro sin frameworks frontend, seguridad defensiva y preparación para contenedores Docker, GitHub Actions, Neon PostgreSQL y Render.

---

## Stack Tecnológico (Versiones Verificadas)

| Capa | Tecnología | Versión Verificada |
|---|---|---|
| Lenguaje / Toolchain | Rust + Cargo | `1.100.0` (Edition `2024`) |
| Framework Web | Axum | `0.8.9` |
| Runtime Asíncrono | Tokio | `1.54.1` |
| Plantillas SSR | Askama + `askama_web` | `0.16.1` / `0.16.0` |
| Base de Datos / Driver | PostgreSQL `17` + SQLx (`tls-rustls-ring-webpki`) | `0.8.6` |
| Seguridad | Argon2id (`argon2 0.5.3`), `axum-extra 0.12.6`, `sha2 0.10.9`, `subtle 2.6.1` | — |
| Frontend | HTML5 + CSS puro + JavaScript vanilla | Sin frameworks |
| Contenedor / CI / Cloud | Docker (multi-stage), GitHub Actions, Neon PostgreSQL, Render | — |

---

## Requisitos

- **Rust estable** (`rustup`, `cargo`, `rustc` con componentes `rustfmt` y `clippy`).
  - En Windows con toolchain `stable-x86_64-pc-windows-gnu`, se requiere compilador C (`gcc`, ej. WinLibs MinGW-w64) para compilar `ring`.
- **PostgreSQL 17** local o una instancia administrada en **Neon PostgreSQL**.
- **Docker** (opcional en local, obligatorio para validar imagen localmente o desplegar en Render).

---

## Instalación y Configuración

1. Clona el repositorio:

   ```bash
   git clone https://github.com/<tu-usuario>/archive-x-classified-archive.git
   cd archive-x-classified-archive
   ```

2. Copia `.env.example` a `.env` (nunca subas `.env` a Git):

   ```bash
   cp .env.example .env
   ```

3. Genera el hash Argon2id para la contraseña del administrador:

   ```bash
   cargo run --bin hash-password -- "TuContrasenaSegura123"
   ```

4. Genera un `SESSION_SECRET` aleatorio (mínimo 32 caracteres, recomendado 64 hex) y completa `.env`.

### Variables de Entorno

| Variable | Obligatoria | Descripción |
|---|---|---|
| `DATABASE_URL` | Sí | Cadena de conexión PostgreSQL (para Neon incluir `?sslmode=require`). |
| `ADMIN_PASSWORD_HASH` | Sí | Hash PHC Argon2id (`$argon2id$...`) del administrador único. |
| `SESSION_SECRET` | Sí | Secreto de alta entropía (>= 32 chars) para firmar tokens CSRF y derivar hashes de sesión. |
| `PORT` | No | Puerto TCP de escucha (`0.0.0.0:${PORT}`, por defecto `8080`). Render lo inyecta automáticamente. |
| `APP_ENV` | No | `development` o `production` (activa flag `Secure` en cookies cuando es `production`). |
| `RUST_LOG` | No | Filtro de logs (ej. `archive_x=info,tower_http=info`). |

---

## Ejecución Local y Base de Datos

Al arrancar, la aplicación ejecuta automáticamente las migraciones versionadas ubicadas en `migrations/`:

- `0001_create_case_files.sql`: tabla `case_files`, secuencia concurrente `case_code_seq` (`AX-YYYY-NNNN`), restricciones `CHECK` e índices.
- `0002_create_admin_sessions.sql`: tabla auxiliar `admin_sessions` para sesiones administrativas y tokens CSRF.
- `0003_seed_fictional_cases.sql`: carga idempotente de 5 expedientes ficticios iniciales si la tabla está vacía.

Para iniciar el servidor:

```bash
cargo run --bin archive-x
```

Endpoints principales:
- `/` — **Investigation Dashboard**: métricas desde PostgreSQL, búsqueda, filtros y ordenamiento.
- `/cases/{id}` — **Case Dossier**: detalle completo, acciones y sección `RELATED FILES`.
- `/cases/new` y `/cases/{id}/edit` — **New / Edit Case**: formulario compartido con validación de servidor y alerta de cambios sin guardar (requiere sesión admin).
- `/login` y `/logout` — Acceso administrativo único.
- `/health` — Verificación de salud del servicio y conectividad PostgreSQL (`HTTP 200` / `503`).

---

## Pruebas Automáticas

Las pruebas de integración (`tests/integration_tests.rs`) se ejecutan contra una base de datos PostgreSQL independiente definida por `TEST_DATABASE_URL`:

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
TEST_DATABASE_URL="postgres://archivex:archivex_test@127.0.0.1:5439/archive_x_test" cargo test
cargo build --release
```

Resultados verificados en local contra PostgreSQL 17: **7/7 pruebas de integración aprobadas** (`0 failed`), `0` advertencias en `clippy` y compilación `--release` exitosa.

---

## Docker y Despliegue (Neon + Render)

El proyecto incluye un `Dockerfile` multi-stage que compila los binarios en `rust:1-bookworm` y ejecuta en `debian:bookworm-slim` con `ca-certificates` y usuario no root (`archivex`).

Construcción local con Docker:

```bash
docker build -t archive-x:local .
```

Consulta [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md) para la guía paso a paso de Neon PostgreSQL, GitHub Actions y Render, incluyendo costos y límites de los planes gratuitos.

### URL Pública Verificada

- **Estado:** `PENDIENTE` — Pendiente de creación del repositorio remoto en GitHub, aprovisionamiento del proyecto en Neon PostgreSQL y despliegue en Render por parte del estudiante.

---

## Documentación Académica Adicional

- [docs/FICHA_INVESTIGACION_STACK.md](docs/FICHA_INVESTIGACION_STACK.md)
- [docs/ARQUITECTURA.md](docs/ARQUITECTURA.md)
- [docs/DEPLOYMENT.md](docs/DEPLOYMENT.md)
- [docs/BITACORA_PROMPTS.md](docs/BITACORA_PROMPTS.md)
- [docs/REFLEXION_FINAL.md](docs/REFLEXION_FINAL.md)
