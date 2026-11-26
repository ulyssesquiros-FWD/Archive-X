# ARCHIVE X — Arquitectura del Sistema

> **Aviso:** ARCHIVE X es una plataforma ficticia de documentación de anomalías construida como proyecto académico.

---

## 1. Arquitectura General

ARCHIVE X sigue una arquitectura **monolítica modular Server-Side Rendered (SSR)** en Rust. No existe separación frontend/backend ni API SPA independiente: el servidor Axum procesa cada solicitud HTTP, consulta PostgreSQL mediante SQLx y renderiza HTML seguro en tiempo de compilación con Askama.

```text
Navegador / Cliente HTTP
        │
        ▼  HTTPS (Render) / HTTP (Local)
┌───────────────────────────────────────────────────────────┐
│ Axum Router + Middlewares                                 │
│  ├─ Security Headers (CSP, X-Frame-Options, nosniff)      │
│  ├─ RequestBodyLimit (1 MiB) + Compression + Tracing      │
│  └─ ServeDir (/static -> CSS, JS vanilla, SVG)            │
└───────┬──────────────────────────┬────────────────────────┘
        │                          │
        ▼                          ▼
┌──────────────────┐      ┌─────────────────────────────────┐
│ Handlers         │      │ Security Layer (src/security.rs)│
│  ├─ dashboard.rs │◄────►│  ├─ Argon2id verification       │
│  ├─ cases.rs     │      │  ├─ SHA-256 keyed session tokens│
│  └─ auth.rs      │      │  └─ Constant-time CSRF checks   │
└───────┬──────────┘      └─────────────────────────────────┘
        │
        ▼
┌──────────────────────────────────┐
│ Service Layer (case_service.rs)  │
│  └─ Validación estricta de forms │
└───────┬──────────────────────────┘
        │
        ▼
┌───────────────────────────────────────────────────────────┐
│ Repositories (SQLx + PgPool + rustls-webpki)              │
│  ├─ case_repository.rs    (CRUD, stats, filtros, related) │
│  └─ session_repository.rs (admin_sessions)                │
└───────┬───────────────────────────────────────────────────┘
        │
        ▼
┌───────────────────────────────────────────────────────────┐
│ PostgreSQL / Neon                                         │
│  ├─ case_files + case_code_seq                            │
│  └─ admin_sessions (auxiliar de seguridad)                │
└───────────────────────────────────────────────────────────┘
```

---

## 2. Modelo de Datos (`CaseFile`)

La única entidad de negocio del sistema es `CaseFile`, almacenada en la tabla `case_files`:

| Columna | Tipo PostgreSQL | Restricciones / Reglas |
|---|---|---|
| `id` | `UUID` | `PRIMARY KEY DEFAULT gen_random_uuid()` |
| `case_code` | `VARCHAR(32)` | `NOT NULL UNIQUE` (`AX-YYYY-NNNN` vía `case_code_seq`) |
| `title` | `VARCHAR(180)` | `NOT NULL`, longitud entre 3 y 180 caracteres |
| `category` | `VARCHAR(40)` | `CHECK` en 7 categorías válidas (`UNKNOWN_SIGNAL`, `TEMPORAL_ANOMALY`, `UNIDENTIFIED_OBJECT`, `STRANGE_SIGHTING`, `ENVIRONMENTAL_EVENT`, `UNEXPLAINED_TESTIMONY`, `OTHER`) |
| `location` | `VARCHAR(160)` | `NOT NULL`, longitud entre 2 y 160 caracteres |
| `incident_date` | `DATE` | `NOT NULL` (`YYYY-MM-DD`) |
| `summary` | `VARCHAR(500)` | `NOT NULL`, longitud entre 10 y 500 caracteres |
| `description` | `TEXT` | `NOT NULL`, longitud entre 10 y 10 000 caracteres |
| `evidence_url` | `TEXT NULL` | Opcional; si existe debe usar esquema `http://` o `https://` |
| `status` | `VARCHAR(24)` | `CHECK` en `OPEN`, `INVESTIGATING`, `ARCHIVED`, `RESOLVED` |
| `classification` | `VARCHAR(24)` | `CHECK` en `PUBLIC`, `RESTRICTED`, `CLASSIFIED` |
| `created_at` | `TIMESTAMPTZ` | `NOT NULL DEFAULT NOW()` |
| `updated_at` | `TIMESTAMPTZ` | `NOT NULL DEFAULT NOW()` (actualizado en `UPDATE`) |

### Generación atómica y concurrente de `case_code`

Al insertar un expediente (`case_repository::create`), PostgreSQL evalúa directamente:

```sql
'AX-' || TO_CHAR(CURRENT_DATE, 'YYYY') || '-' || LPAD(nextval('case_code_seq')::text, 4, '0')
```

Dado que `nextval('case_code_seq')` es atómico a nivel de motor PostgreSQL, dos solicitudes concurrentes nunca obtienen el mismo número ni dependen de memoria compartida en la aplicación.

---

## 3. Flujo de Solicitudes y Rutas

| Método | Ruta | Acceso | Propósito |
|---|---|---|---|
| `GET` | `/` | Público | **Pantalla 1 (`Investigation Dashboard`)**: estadísticas desde PostgreSQL, buscador por título/código, filtros por categoría/estado/clasificación, orden y listado de expedientes. |
| `GET` | `/cases/{id}` | Público | **Pantalla 2 (`Case Dossier`)**: expediente completo, acciones y sección `RELATED FILES` calculada en PostgreSQL. |
| `GET` | `/cases/new` | Admin (redirige a `/login` si no autenticado) | **Pantalla 3 (`New Case`)**: formulario de alta. |
| `POST` | `/cases` | Admin + CSRF (`401`/`403`) | Valida en servidor y crea un nuevo `CaseFile`. |
| `GET` | `/cases/{id}/edit` | Admin (redirige a `/login` si no autenticado) | **Pantalla 3 (`Edit Case`)**: formulario precargado. |
| `POST` | `/cases/{id}` | Admin + CSRF (`401`/`403`) | Valida en servidor y actualiza el `CaseFile`. |
| `POST` | `/cases/{id}/delete` | Admin + CSRF (`401`/`403`) | Elimina el expediente tras confirmación en UI. |
| `GET` | `/login` | Público | Pantalla de verificación de contraseña administrativa. |
| `POST` | `/login` | Público + Login CSRF | Verifica `ADMIN_PASSWORD_HASH` con Argon2id y emite cookie `HttpOnly`. |
| `POST` | `/logout` | Admin + CSRF | Elimina la sesión en `admin_sessions` y expira la cookie. |
| `GET` | `/health` | Público | Ejecuta `SELECT 1` contra PostgreSQL (`200 OK` o `503 Service Unavailable`). |

---

## 4. Repositorios y Funcionalidad `RELATED FILES`

- **`src/repositories/case_repository.rs`**:
  - `get_stats`: calcula `total_cases`, `open_cases`, `investigating_cases` y `resolved_cases` en una sola consulta agregada `FILTER (WHERE ...)`.
  - `list`: construye consultas parametrizadas dinámicas con `sqlx::QueryBuilder` y una cláusula `ORDER BY` estrictamente restringida a 4 variantes permitidas.
  - `find_related`: busca hasta 6 expedientes distintos (`id <> $1`) donde `category = $2 OR LOWER(location) = LOWER($3)`, priorizando aquellos que coinciden en ambos atributos. No utiliza IA ni afirma causalidad.
- **`src/repositories/session_repository.rs`**:
  - Gestiona únicamente `admin_sessions` almacenando `token_hash` (SHA-256 con clave `SESSION_SECRET`), `csrf_token` y `expires_at`.

---

## 5. Plantillas y Capa Visual

- `templates/base.html`: estructura común, emblema SVG, subtítulo `ANOMALY INVESTIGATION DIVISION`, lema, estado del sistema, barra de autenticación y nota de ficción.
- `templates/dashboard.html`: métricas de telemetría, barra de búsqueda/filtros y tarjetas editoriales.
- `templates/case_detail.html`: ficha completa, diálogo `<dialog>` nativo para confirmar eliminación y bloque `RELATED FILES`.
- `templates/case_form.html`: plantilla reutilizable para creación y edición con conservación de valores en errores `422` y protección JavaScript contra pérdida de cambios sin guardar.
- `static/css/archive-x.css`: CSS puro sin frameworks usando la paleta oficial (`#080B0D`, `#111719`, `#8CE4B0`, `#3B8362`, `#E8B866`, `#D65C5C`, `#9CAAA2`).
