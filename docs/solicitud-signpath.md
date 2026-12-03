# Solicitud de firma gratuita a SignPath Foundation (borrador)

Fecha: 2026-12-03 · **Aplazada por el dueño (decisión 85): por ahora Manna rust avanza sin firmar.** Este borrador queda para cuando tenga su primera versión pública. No se ha enviado ni publicado nada. El formulario (<https://signpath.org/apply>) tiene reCAPTCHA y dos casillas de aceptación, así que lo envía el dueño. Las condiciones están en <https://signpath.org/terms>, leídas el 2026-12-03.

## Lo que pide SignPath y cómo está Manna

| Condición | Manna hoy |
| --- | --- |
| Licencia aprobada por OSI, sin componentes privativos | Cumple: AGPL-3.0 |
| Mantenido | Cumple: 81 versiones desde el 2026-10-03 |
| Ya publicado «en la forma que se va a firmar» | A medias: está publicado el instalador de Windows de Manna web. Manna rust no tiene versión pública |
| «Cierta reputación comprobable»; el formulario pide pruebas de que es «ampliamente usado o de confianza» | **Flojo**: 0 estrellas, 0 bifurcaciones, 1 autor, 227 descargas, 3 iglesias |
| Página «Code signing policy» en la portada y en la página de descargas | Falta: el borrador está abajo |
| Verificación en dos pasos de todo el equipo | Cumple |
| Se compila en un sistema automático desde el repositorio público | Cumple: GitHub Actions |
| Cada versión se aprueba a mano para firmarla | Lo hace el dueño |
| Instrucciones para desinstalar | Hay que comprobar que el `README.md` las tenga |

## Respuestas del formulario (en inglés, como las pide)

- **Project Name:** Manna – Church projection app
- **Repository URL:** https://github.com/delosriosmedia/manna
- **Homepage URL:** https://github.com/delosriosmedia/manna
- **Download URL:** https://github.com/delosriosmedia/manna/releases/latest
- **Privacy Policy URL:** el enlace a la sección «Privacy» de la página de abajo, cuando esté publicada.
- **Wikipedia URL:** vacío.
- **Tagline:** Free, open-source projection software for churches: lyrics, Bible, media and slides, controlled from any phone on the local network.
- **Category:** la más cercana de la lista (multimedia o presentaciones).
- **Description:** Manna lets a church project hymn lyrics, Bible verses, images, videos and slide decks from one computer, while volunteers control the service from their phones over the local network. It works without internet during the service, needs no technical knowledge to install, and is developed in the open under the AGPL-3.0 license.
- **Reputation:** Used every week by three churches in Colombia since October 2026. 81 public releases and 227 installer downloads on GitHub. All installers are built by GitHub Actions from the public repository.
- **Maintainer Type:** individual.
- **Build System:** GitHub Actions.
- **First Name, Last Name, Email, Company Name:** los del dueño. No se escriben aquí: el repositorio es público.
- **Primary Discovery Channel:** el que corresponda.

## Página «Code signing policy» (borrador, para `README.md` o un archivo propio)

```markdown
## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Committers and reviewers:** [the repository owner](https://github.com/delosriosmedia)
- **Approvers:** [the repository owner](https://github.com/delosriosmedia)

Every release is built by GitHub Actions from this public repository, and each signing request is approved by hand.

### Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.
```

## Antes de enviar

1. Publicar la página de arriba y nombrar a SignPath en la página de descargas.
2. Comprobar que el `README.md` dice cómo desinstalar.
3. Decidir si se envía ya, con el instalador de Manna web, o cuando Manna rust tenga su primera versión pública.
