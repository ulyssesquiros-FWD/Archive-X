# ARCHIVE X — Guía de Despliegue en Producción (Neon + Render + Docker)

> **Importante:** No incluir nunca credenciales reales ni hashes en el repositorio Git. Configurar todos los secretos directamente en las variables de entorno de la plataforma.

---

## 1. Costos y Limitaciones de los Planes Seleccionados

| Servicio | Plan | Costo / Tarjeta | Límites y Comportamiento Relevante |
|---|---|---|---|
| **Neon PostgreSQL** | Free | \$0/mes — **No requiere tarjeta de crédito** | 1 GB de almacenamiento por proyecto, 100 CU-hours/mes, 5 GB de egress/mes, scale-to-zero tras **5 minutos** de inactividad (latencia breve al despertar). **No expira a los 30 días**, preservando los datos entre despliegues. |
| **Render Web Service** | Free / Hobby | \$0/mes — **No requiere tarjeta de crédito** | 512 MB RAM, 750 horas de instancia/mes, despliegue Docker con HTTPS automático. Se suspende tras **15 minutos** de inactividad (*cold start* de ~30–60 s en la primera petición tras reposo). |

---

## 2. Paso 1 — Crear Base de Datos en Neon PostgreSQL

1. Inicia sesión en [Neon](https://neon.tech) y crea un proyecto nuevo (por ejemplo `archive-x-prod`, PostgreSQL 17).
2. En el panel **Connection Details**, copia la cadena **Connection String** (asegúrate de que incluya `?sslmode=require`, por ejemplo: `postgresql://usuario:password@ep-xxxx.region.aws.neon.tech/neondb?sslmode=require`).
3. No necesitas ejecutar scripts manuales: al arrancar `ARCHIVE X`, `sqlx::migrate!("./migrations")` aplicará automáticamente las migraciones `0001`, `0002` y `0003` (seed inicial idempotente).

---

## 3. Paso 2 — Generar Secretos Seguros en Local

1. Genera el hash Argon2id para la contraseña administrativa (sin guardarlo en archivos versionados):

   ```bash
   cargo run --bin hash-password -- "TuContrasenaFuerteDeAdministrador"
   ```

   Copia la línea `$argon2id$...` generada.

2. Genera un `SESSION_SECRET` aleatorio de al menos 64 caracteres hexadecimales:

   - En PowerShell:
     ```powershell
     -join ((1..32) | ForEach-Object { '{0:x2}' -f (Get-Random -Maximum 256) })
     ```
   - En Linux/macOS:
     ```bash
     openssl rand -hex 32
     ```

---

## 4. Paso 3 — Subir el Repositorio a GitHub

1. Crea un repositorio público en GitHub llamado exacto: `archive-x-classified-archive`.
2. Conecta el remoto y sube la rama `main`:

   ```bash
   git remote add origin https://github.com/<tu-usuario>/archive-x-classified-archive.git
   git push -u origin main
   ```

3. Verifica en la pestaña **Actions** de GitHub que el workflow `ARCHIVE X CI` (`fmt`, `clippy`, `test`, `build --release`) pase en verde.

---

## 5. Paso 4 — Desplegar en Render con Docker

1. En [Render](https://render.com), selecciona **New + -> Web Service**.
2. Conecta el repositorio `archive-x-classified-archive`.
3. Configura:
   - **Language / Environment:** `Docker`
   - **Branch:** `main`
   - **Instance Type:** `Free`
   - **Health Check Path:** `/health`
4. Añade las **Environment Variables**:
   - `DATABASE_URL` = *(cadena `sslmode=require` de Neon)*
   - `ADMIN_PASSWORD_HASH` = *(hash `$argon2id$...` generado en el Paso 2)*
   - `SESSION_SECRET` = *(secreto aleatorio de 64 caracteres generado en el Paso 2)*
   - `APP_ENV` = `production`
   - `RUST_LOG` = `archive_x=info,tower_http=info`
   - *(No fijes un `PORT` estático; Render inyecta `PORT` automáticamente y la app escucha en `0.0.0.0:${PORT}`.)*
5. Haz clic en **Deploy Web Service**.

---

## 6. Paso 5 — Verificación Real Post-Despliegue

Una vez Render muestre estado **Live** y entregue tu URL pública `https://<tu-servicio>.onrender.com`:

1. Verifica `GET https://<tu-servicio>.onrender.com/health` -> debe responder `HTTP 200` con `{"database":"connected","service":"archive-x","status":"ok"}`.
2. Abre `/` en el navegador y comprueba que los 5 expedientes ficticios iniciales aparezcan junto con sus estadísticas.
3. Inicia sesión en `/login` con tu contraseña administrativa y verifica que la cookie `ax_session` tenga `HttpOnly` y `Secure`.
4. Registra un expediente nuevo (`NEW CASE`), comprueba la sección `RELATED FILES`, edítalo (`EDIT CASE`) y elimina un expediente de prueba (`DELETE CASE`).
5. Dispara un **Manual Deploy** en Render o espera un reinicio, recarga `/` y confirma que los cambios persisten en Neon PostgreSQL.
