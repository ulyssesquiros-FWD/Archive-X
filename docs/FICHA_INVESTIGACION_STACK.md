# ARCHIVE X — Ficha de Investigación del Stack Tecnológico

> **Nota:** ARCHIVE X es un proyecto académico de ficción. Todos los expedientes, códigos, ubicaciones y testimonios de demostración son ficticios.

---

## 1. Rust (`1.100.0`, Edition `2024`)

* **¿Qué es?** Lenguaje de programación compilado de sistemas enfocado en seguridad de memoria, concurrencia sin carreras de datos y alto rendimiento sin recolector de basura.
* **Función en ARCHIVE X:** Ejecuta toda la lógica del servidor HTTP, validación de formularios, renderizado de plantillas HTML, criptografía de autenticación y comunicación con PostgreSQL en un único binario nativo ligero (compatible con el límite de 512 MB RAM del plan Free de Render).

## 2. Cargo (`1.100.0`)

* **¿Qué es?** Gestor de paquetes, compilador de proyectos, ejecutor de pruebas (`cargo test`), formateador (`cargo fmt`) y linter (`cargo clippy`) oficial del ecosistema Rust.
* **Función en ARCHIVE X:** Administra las dependencias exactas en `Cargo.toml` y `Cargo.lock`, compila tanto el servidor (`archive-x`) como la utilidad CLI (`hash-password`), y ejecuta las verificaciones automáticas en local y en GitHub Actions.

## 3. Axum (`0.8.9`)

* **¿Qué es?** Framework web ergonómico y modular construido sobre `hyper`, `tower` y `tokio` por el equipo de Tokio.
* **Función en ARCHIVE X:** Define el enrutamiento (`/` , `/cases/{id}`, `/cases/new`, `/login`, `/logout`, `/health`), extrae formularios y query strings tipados, comparte el estado `AppState` (`PgPool` y `AppConfig`) y aplica middlewares de seguridad.
* **Particularidad técnica:** En Axum 0.8 la sintaxis de parámetros de ruta usa llaves (`/cases/{id}`) en lugar de dos puntos (`:id`).

## 4. Tokio (`1.54.1`)

* **¿Qué es?** Runtime asíncrono para Rust basado en un planificador multihilo orientado a eventos (I/O no bloqueante).
* **Función en ARCHIVE X:** Impulsa el servidor TCP (`TcpListener`), coordina las operaciones asíncronas sobre el pool de PostgreSQL y gestiona señales del sistema (`Ctrl+C` / `SIGTERM`) para realizar un cierre ordenado (*graceful shutdown*).

## 5. Askama (`0.16.1`) + `askama_web` (`0.16.0`)

* **¿Qué es?** Motor de plantillas HTML tipo Jinja2 que compila las vistas directamente a código Rust en tiempo de compilación, verificando tipos de variables y escapando salidas HTML automáticamente.
* **Función en ARCHIVE X:** Renderiza todas las pantallas desde el servidor (`dashboard.html`, `case_detail.html`, `case_form.html`, `login.html`, `error.html`) heredando de `base.html`, protegiendo contra XSS sin requerir un frontend separado en JavaScript.
* **Particularidad técnica:** A partir de Askama `0.13+`, el antiguo paquete `askama_axum` fue reemplazado por `askama_web` con la feature `axum-0.8` y `#[derive(Template, WebTemplate)]`.

## 6. SQLx (`0.8.6`)

* **¿Qué es?** Librería SQL asíncrona en Rust puro que soporta pools de conexiones, consultas parametrizadas, mapeo a structs (`FromRow`), TLS nativo (`tls-rustls-ring-webpki`) y migraciones versionadas.
* **Función en ARCHIVE X:** Administra el `PgPool`, ejecuta migraciones automáticas al iniciar la aplicación (`sqlx::migrate!("./migrations")`) y realiza consultas preparadas en tiempo de ejecución para CRUD, estadísticas del dashboard, filtros dinámicos seguros, generación concurrente de `case_code` y correlación de `RELATED FILES`.
* **Decisión técnica:** Se evitan las macros `sqlx::query!` en favor de `sqlx::query_as` / `QueryBuilder` para que Docker y CI puedan compilar sin necesitar una conexión activa a Neon durante `cargo build`.

## 7. PostgreSQL (`17`) y Neon PostgreSQL

* **¿Qué es?** Sistema de gestión de bases de datos relacional objeto-relacional de código abierto; **Neon** ofrece PostgreSQL administrado serverless en la nube con TLS obligatorio.
* **Función en ARCHIVE X:** Persiste de forma duradera la entidad principal `case_files` (con restricciones `CHECK`, índices y secuencia `case_code_seq`) y la tabla auxiliar mínima `admin_sessions` para sesiones seguras.
* **Plan seleccionado (Neon Free):** \$0/mes, sin tarjeta de crédito requerida, 1 GB de almacenamiento por proyecto, 100 CU-hours/mes, scale-to-zero tras 5 minutos de inactividad y persistencia continua entre despliegues (sin caducidad de 30 días).

## 8. Docker

* **¿Qué es?** Plataforma de contenedores que empaqueta la aplicación y sus dependencias en imágenes reproducibles.
* **Función en ARCHIVE X:** Se implementa un `Dockerfile` multi-stage: la etapa `builder` (`rust:1.100-bookworm`) compila los binarios optimizados `--release` y la etapa `runtime` (`debian:bookworm-slim`) copia únicamente los binarios, `static/`, `migrations/` y `ca-certificates`, ejecutándose bajo el usuario sin privilegios `archivex`.

## 9. Render

* **¿Qué es?** Plataforma PaaS en la nube que construye y ejecuta servicios web desde un `Dockerfile` con HTTPS automático.
* **Función en ARCHIVE X:** Aloja el contenedor Docker en producción escuchando dinámicamente en `0.0.0.0:${PORT}`, inyecta secretos mediante variables de entorno y supervisa la disponibilidad mediante `GET /health`.
* **Plan seleccionado (Render Free / Hobby):** \$0/mes, sin tarjeta de crédito requerida, 512 MB RAM, 750 horas/mes y suspensión automática tras 15 minutos de inactividad (cold start aproximado de 30–60 s al despertar).
