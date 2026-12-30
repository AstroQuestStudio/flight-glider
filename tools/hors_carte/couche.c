/* Couche Vulkan de mesure hors carte.
 *
 * Avec AMD_FORCE_FAMILY, le pilote RADV se fait passer pour une puce donnée : il sait compiler les shaders, mais rien ne
 * s'exécute et il ne déclare ni mémoire ni écran. Cette couche répond à sa place à tout ce qui devrait s'exécuter, pour que
 * le jeu aille jusqu'à la compilation de ses pipelines, et marque dans le journal à quel pipeline appartiennent les
 * statistiques que le pilote imprime (RADV_DEBUG=shaderstats). Un seul périphérique, sans prétention.
 */
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <vulkan/vk_layer.h>
#include <vulkan/vulkan.h>

static PFN_vkGetInstanceProcAddr gipa;
static PFN_vkGetDeviceProcAddr gdpa;

/* ---------------------------------------------------------------- fausses poignées, jamais transmises au pilote */

#define MARQUE 0xFA0Eull
static uint64_t faux(void) {
    static uint64_t f = MARQUE << 48;
    return __atomic_add_fetch(&f, 1, __ATOMIC_SEQ_CST);
}
static void rien(void) {}
static VkResult reussi(void) { return VK_SUCCESS; }
static VkResult creer_faux(VkDevice d, const void *i, const VkAllocationCallbacks *a, uint64_t *o) {
    *o = faux();
    return VK_SUCCESS;
}
static VkResult allouer_jeux(VkDevice d, const VkDescriptorSetAllocateInfo *i, VkDescriptorSet *o) {
    for (uint32_t k = 0; k < i->descriptorSetCount; k++) o[k] = (VkDescriptorSet)faux();
    return VK_SUCCESS;
}

/* ---------------------------------------------------------------- mémoire : de la mémoire ordinaire, à la demande */

#define N 65536
static pthread_mutex_t verrou = PTHREAD_MUTEX_INITIALIZER;
static struct { uint64_t m; VkDeviceSize taille; void *p; } memoire[N];
static struct { uint64_t s, v; } semaphores[N];
static int n_memoire, n_semaphores;

static VkResult allouer(VkDevice d, const VkMemoryAllocateInfo *i, const VkAllocationCallbacks *a, VkDeviceMemory *o) {
    *o = (VkDeviceMemory)faux();
    pthread_mutex_lock(&verrou);
    int k = 0;
    while (k < n_memoire && memoire[k].m) k++;
    if (k < N) {
        memoire[k].m = (uint64_t)*o;
        memoire[k].taille = i->allocationSize;
        memoire[k].p = NULL;
        if (k == n_memoire) n_memoire++;
    }
    pthread_mutex_unlock(&verrou);
    return VK_SUCCESS;
}
static void liberer(VkDevice d, VkDeviceMemory m, const VkAllocationCallbacks *a) {
    pthread_mutex_lock(&verrou);
    for (int k = 0; k < n_memoire; k++)
        if (memoire[k].m == (uint64_t)m) {
            free(memoire[k].p);
            memoire[k].p = NULL;
            memoire[k].m = 0;
            break;
        }
    pthread_mutex_unlock(&verrou);
}
static VkResult projeter(VkDevice d, VkDeviceMemory m, VkDeviceSize debut, VkDeviceSize s, VkMemoryMapFlags f, void **o) {
    VkResult r = VK_ERROR_MEMORY_MAP_FAILED;
    pthread_mutex_lock(&verrou);
    for (int k = 0; k < n_memoire; k++)
        if (memoire[k].m == (uint64_t)m) {
            if (!memoire[k].p) memoire[k].p = calloc(1, memoire[k].taille);
            if (memoire[k].p) {
                *o = (char *)memoire[k].p + debut;
                r = VK_SUCCESS;
            }
            break;
        }
    pthread_mutex_unlock(&verrou);
    return r;
}
static PFN_vkGetBufferMemoryRequirements bas_tampon;
static PFN_vkGetBufferMemoryRequirements2 bas_tampon2;
static void completer(VkMemoryRequirements *r) {
    r->memoryTypeBits = 0x7;
    if (!r->alignment) r->alignment = 256;
    if (!r->size) r->size = 65536;
}
static void exigences_tampon(VkDevice d, VkBuffer b, VkMemoryRequirements *r) {
    bas_tampon(d, b, r);
    completer(r);
}
static void exigences_tampon2(VkDevice d, const VkBufferMemoryRequirementsInfo2 *i, VkMemoryRequirements2 *r) {
    bas_tampon2(d, i, r);
    completer(&r->memoryRequirements);
}
static void exigences_image(VkDevice d, VkImage i, VkMemoryRequirements *r) {
    *r = (VkMemoryRequirements){ .size = 1u << 22, .alignment = 4096, .memoryTypeBits = 0x7 };
}
static void exigences_image2(VkDevice d, const void *i, VkMemoryRequirements2 *r) {
    exigences_image(d, VK_NULL_HANDLE, &r->memoryRequirements);
}
static void disposition(VkDevice d, VkImage i, const VkImageSubresource *s, VkSubresourceLayout *l) {
    *l = (VkSubresourceLayout){ .rowPitch = 16384, .size = 1u << 24 };
}

/* ---------------------------------------------------------------- envois et attentes : tout est déjà fini */

static void signaler(VkSemaphore s, uint64_t v) {
    pthread_mutex_lock(&verrou);
    int i = 0;
    while (i < n_semaphores && semaphores[i].s != (uint64_t)s) i++;
    if (i == n_semaphores && n_semaphores < N) {
        semaphores[i].s = (uint64_t)s;
        semaphores[i].v = 0;
        n_semaphores++;
    }
    if (i < N && v > semaphores[i].v) semaphores[i].v = v;
    pthread_mutex_unlock(&verrou);
}
static VkResult envoyer(VkQueue q, uint32_t n, const VkSubmitInfo *s, VkFence f) {
    for (uint32_t i = 0; i < n; i++)
        for (const VkBaseInStructure *x = s[i].pNext; x; x = x->pNext)
            if (x->sType == VK_STRUCTURE_TYPE_TIMELINE_SEMAPHORE_SUBMIT_INFO) {
                const VkTimelineSemaphoreSubmitInfo *t = (const void *)x;
                for (uint32_t k = 0; k < s[i].signalSemaphoreCount && k < t->signalSemaphoreValueCount; k++)
                    signaler(s[i].pSignalSemaphores[k], t->pSignalSemaphoreValues[k]);
            }
    return VK_SUCCESS;
}
static VkResult envoyer2(VkQueue q, uint32_t n, const VkSubmitInfo2 *s, VkFence f) {
    for (uint32_t i = 0; i < n; i++)
        for (uint32_t k = 0; k < s[i].signalSemaphoreInfoCount; k++)
            signaler(s[i].pSignalSemaphoreInfos[k].semaphore, s[i].pSignalSemaphoreInfos[k].value);
    return VK_SUCCESS;
}
static VkResult valeur(VkDevice d, VkSemaphore s, uint64_t *v) {
    *v = 0;
    pthread_mutex_lock(&verrou);
    for (int i = 0; i < n_semaphores; i++)
        if (semaphores[i].s == (uint64_t)s) *v = semaphores[i].v;
    pthread_mutex_unlock(&verrou);
    return VK_SUCCESS;
}
static VkResult resultats(VkDevice d, VkQueryPool p, uint32_t a, uint32_t n, size_t s, void *o, VkDeviceSize pas, VkQueryResultFlags f) {
    memset(o, 0, s);
    return VK_SUCCESS;
}

static PFN_vkCreateSemaphore bas_semaphore;
static PFN_vkDestroySemaphore bas_detruire_semaphore;
static VkResult creer_semaphore(VkDevice d, const VkSemaphoreCreateInfo *i, const VkAllocationCallbacks *a, VkSemaphore *o) {
    VkResult r = bas_semaphore(d, i, a, o);
    if (r != VK_SUCCESS) {
        *o = (VkSemaphore)faux(); /* sans carte, ni sémaphore exportable ni ligne de temps */
        r = VK_SUCCESS;
    }
    return r;
}
static void detruire_semaphore(VkDevice d, VkSemaphore s, const VkAllocationCallbacks *a) {
    if (((uint64_t)s >> 48) != MARQUE) bas_detruire_semaphore(d, s, a);
}

/* ---------------------------------------------------------------- affichage */

static VkResult images_affichage(VkDevice d, VkSwapchainKHR s, uint32_t *n, VkImage *o) {
    if (o)
        for (uint32_t k = 0; k < *n && k < 3; k++) o[k] = (VkImage)faux();
    *n = 3;
    return VK_SUCCESS;
}
static VkResult image_suivante(VkDevice d, VkSwapchainKHR s, uint64_t t, VkSemaphore m, VkFence f, uint32_t *i) {
    *i = 0;
    return VK_SUCCESS;
}
static VkResult modes(VkPhysicalDevice p, VkSurfaceKHR s, uint32_t *n, VkPresentModeKHR *m) {
    if (m && *n >= 2) {
        m[0] = VK_PRESENT_MODE_FIFO_KHR;
        m[1] = VK_PRESENT_MODE_IMMEDIATE_KHR;
    }
    *n = 2;
    return VK_SUCCESS;
}
static VkResult formats(VkPhysicalDevice p, VkSurfaceKHR s, uint32_t *n, VkSurfaceFormatKHR *f) {
    if (f && *n >= 2) {
        f[0] = (VkSurfaceFormatKHR){ VK_FORMAT_B8G8R8A8_SRGB, VK_COLOR_SPACE_SRGB_NONLINEAR_KHR };
        f[1] = (VkSurfaceFormatKHR){ VK_FORMAT_B8G8R8A8_UNORM, VK_COLOR_SPACE_SRGB_NONLINEAR_KHR };
    }
    *n = 2;
    return VK_SUCCESS;
}
static VkResult capacites(VkPhysicalDevice p, VkSurfaceKHR s, VkSurfaceCapabilitiesKHR *c) {
    *c = (VkSurfaceCapabilitiesKHR){
        .minImageCount = 2,
        .maxImageCount = 8,
        .currentExtent = { 1280, 720 },
        .minImageExtent = { 1, 1 },
        .maxImageExtent = { 16384, 16384 },
        .maxImageArrayLayers = 1,
        .supportedTransforms = VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR,
        .currentTransform = VK_SURFACE_TRANSFORM_IDENTITY_BIT_KHR,
        .supportedCompositeAlpha = VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR,
        .supportedUsageFlags = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT,
    };
    return VK_SUCCESS;
}
static VkResult presentable(VkPhysicalDevice p, uint32_t q, VkSurfaceKHR s, VkBool32 *o) {
    *o = VK_TRUE;
    return VK_SUCCESS;
}
static void memoire_declaree(VkPhysicalDevice p, VkPhysicalDeviceMemoryProperties *m) {
    memset(m, 0, sizeof *m);
    m->memoryHeapCount = 2;
    m->memoryHeaps[0] = (VkMemoryHeap){ 8ull << 30, VK_MEMORY_HEAP_DEVICE_LOCAL_BIT };
    m->memoryHeaps[1] = (VkMemoryHeap){ 16ull << 30, 0 };
    m->memoryTypeCount = 3;
    VkMemoryPropertyFlags vu = VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT;
    m->memoryTypes[0] = (VkMemoryType){ VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT, 0 };
    m->memoryTypes[1] = (VkMemoryType){ vu, 1 };
    m->memoryTypes[2] = (VkMemoryType){ vu | VK_MEMORY_PROPERTY_HOST_CACHED_BIT, 1 };
}
static void memoire_declaree2(VkPhysicalDevice p, VkPhysicalDeviceMemoryProperties2 *m) {
    memoire_declaree(p, &m->memoryProperties);
}

/* ---------------------------------------------------------------- marques dans le journal */

static PFN_vkCreateShaderModule bas_module;
static PFN_vkCreateGraphicsPipelines bas_graphique;
static PFN_vkCreateComputePipelines bas_calcul;
/* Une compilation à la fois, pour que les statistiques imprimées entre deux marques soient bien les siennes. */
static pthread_mutex_t compilation = PTHREAD_MUTEX_INITIALIZER;

static VkResult module(VkDevice d, const VkShaderModuleCreateInfo *i, const VkAllocationCallbacks *a, VkShaderModule *o) {
    static unsigned suivant;
    VkResult r = bas_module(d, i, a, o);
    const char *dossier = getenv("COUCHE_MODULES");
    if (dossier && r == VK_SUCCESS) {
        /* Un numéro par module : le pilote réutilise l'adresse d'un module détruit. */
        unsigned numero = __atomic_add_fetch(&suivant, 1, __ATOMIC_SEQ_CST);
        fprintf(stderr, "[couche] module %llx %u\n", (unsigned long long)*o, numero);
        char chemin[1024];
        snprintf(chemin, sizeof chemin, "%s/%u.spv", dossier, numero);
        FILE *f = fopen(chemin, "wb");
        if (f) {
            fwrite(i->pCode, 1, i->codeSize, f);
            fclose(f);
        }
    }
    return r;
}
static void marquer_etage(const VkPipelineShaderStageCreateInfo *s) {
    fprintf(stderr, "[couche] etage %d %llx %s\n", s->stage, (unsigned long long)s->module, s->pName);
}
static VkResult graphiques(VkDevice d, VkPipelineCache c, uint32_t n, const VkGraphicsPipelineCreateInfo *i, const VkAllocationCallbacks *a, VkPipeline *o) {
    pthread_mutex_lock(&compilation);
    fprintf(stderr, "[couche] debut\n");
    for (uint32_t k = 0; k < i[0].stageCount; k++) marquer_etage(&i[0].pStages[k]);
    VkResult r = bas_graphique(d, c, n, i, a, o);
    fprintf(stderr, "[couche] fin graphique %llx\n", (unsigned long long)o[0]);
    pthread_mutex_unlock(&compilation);
    return r;
}
static VkResult calculs(VkDevice d, VkPipelineCache c, uint32_t n, const VkComputePipelineCreateInfo *i, const VkAllocationCallbacks *a, VkPipeline *o) {
    pthread_mutex_lock(&compilation);
    fprintf(stderr, "[couche] debut\n");
    marquer_etage(&i[0].stage);
    VkResult r = bas_calcul(d, c, n, i, a, o);
    fprintf(stderr, "[couche] fin calcul %llx\n", (unsigned long long)o[0]);
    pthread_mutex_unlock(&compilation);
    return r;
}
static VkResult nommer(VkDevice d, const VkDebugUtilsObjectNameInfoEXT *i) {
    if (i->objectType == VK_OBJECT_TYPE_PIPELINE && i->pObjectName)
        fprintf(stderr, "[couche] nom %llx %s\n", (unsigned long long)i->objectHandle, i->pObjectName);
    return VK_SUCCESS;
}

/* ---------------------------------------------------------------- branchement */

#define F(nom, f) if (!strcmp(n, nom)) return (PFN_vkVoidFunction)(f);
#define BAS(nom, v, f) if (!strcmp(n, nom)) { v = (void *)bas; return (PFN_vkVoidFunction)(f); }

static VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL GDPA(VkDevice d, const char *n) {
    PFN_vkVoidFunction bas = gdpa(d, n);
    F("vkGetDeviceProcAddr", GDPA)
    if (!bas) return NULL;
    /* Aucune commande n'est enregistrée. */
    if (!strncmp(n, "vkCmd", 5)) return (PFN_vkVoidFunction)rien;
    F("vkBeginCommandBuffer", reussi) F("vkEndCommandBuffer", reussi) F("vkResetCommandBuffer", reussi) F("vkResetCommandPool", reussi)
    F("vkQueueSubmit", envoyer) F("vkQueueSubmit2", envoyer2) F("vkQueueSubmit2KHR", envoyer2)
    F("vkQueueWaitIdle", reussi) F("vkDeviceWaitIdle", reussi) F("vkWaitForFences", reussi) F("vkGetFenceStatus", reussi)
    F("vkWaitSemaphores", reussi) F("vkWaitSemaphoresKHR", reussi) F("vkGetSemaphoreCounterValue", valeur) F("vkGetSemaphoreCounterValueKHR", valeur)
    BAS("vkCreateSemaphore", bas_semaphore, creer_semaphore) BAS("vkDestroySemaphore", bas_detruire_semaphore, detruire_semaphore)
    F("vkAllocateMemory", allouer) F("vkFreeMemory", liberer) F("vkMapMemory", projeter) F("vkUnmapMemory", rien)
    F("vkFlushMappedMemoryRanges", reussi) F("vkInvalidateMappedMemoryRanges", reussi)
    F("vkBindBufferMemory", reussi) F("vkBindImageMemory", reussi)
    F("vkBindBufferMemory2", reussi) F("vkBindBufferMemory2KHR", reussi) F("vkBindImageMemory2", reussi) F("vkBindImageMemory2KHR", reussi)
    BAS("vkGetBufferMemoryRequirements", bas_tampon, exigences_tampon)
    BAS("vkGetBufferMemoryRequirements2", bas_tampon2, exigences_tampon2) BAS("vkGetBufferMemoryRequirements2KHR", bas_tampon2, exigences_tampon2)
    F("vkGetImageMemoryRequirements", exigences_image)
    F("vkGetImageMemoryRequirements2", exigences_image2) F("vkGetImageMemoryRequirements2KHR", exigences_image2)
    F("vkGetImageSubresourceLayout", disposition)
    F("vkCreateImage", creer_faux) F("vkDestroyImage", rien) F("vkCreateImageView", creer_faux) F("vkDestroyImageView", rien)
    F("vkCreateBufferView", creer_faux) F("vkDestroyBufferView", rien) F("vkCreateSampler", creer_faux) F("vkDestroySampler", rien)
    F("vkCreateFramebuffer", creer_faux) F("vkDestroyFramebuffer", rien)
    F("vkAllocateDescriptorSets", allouer_jeux) F("vkFreeDescriptorSets", reussi) F("vkResetDescriptorPool", reussi)
    F("vkUpdateDescriptorSets", rien) F("vkUpdateDescriptorSetWithTemplate", rien)
    F("vkGetQueryPoolResults", resultats)
    F("vkCreateSwapchainKHR", creer_faux) F("vkDestroySwapchainKHR", rien) F("vkGetSwapchainImagesKHR", images_affichage)
    F("vkAcquireNextImageKHR", image_suivante) F("vkQueuePresentKHR", reussi)
    F("vkSetDebugUtilsObjectNameEXT", nommer)
    BAS("vkCreateShaderModule", bas_module, module)
    BAS("vkCreateGraphicsPipelines", bas_graphique, graphiques)
    BAS("vkCreateComputePipelines", bas_calcul, calculs)
    return bas;
}

static VKAPI_ATTR VkResult VKAPI_CALL creer_peripherique(VkPhysicalDevice p, const VkDeviceCreateInfo *ci, const VkAllocationCallbacks *a, VkDevice *o) {
    VkLayerDeviceCreateInfo *l = (void *)ci->pNext;
    while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO && l->function == VK_LAYER_LINK_INFO)) l = (void *)l->pNext;
    if (!l) return VK_ERROR_INITIALIZATION_FAILED;
    PFN_vkGetInstanceProcAddr suivant = l->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    gdpa = l->u.pLayerInfo->pfnNextGetDeviceProcAddr;
    l->u.pLayerInfo = l->u.pLayerInfo->pNext;
    PFN_vkCreateDevice creer = (PFN_vkCreateDevice)suivant(VK_NULL_HANDLE, "vkCreateDevice");
    return creer(p, ci, a, o);
}
static VKAPI_ATTR VkResult VKAPI_CALL creer_instance(const VkInstanceCreateInfo *ci, const VkAllocationCallbacks *a, VkInstance *o) {
    VkLayerInstanceCreateInfo *l = (void *)ci->pNext;
    while (l && !(l->sType == VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO && l->function == VK_LAYER_LINK_INFO)) l = (void *)l->pNext;
    if (!l) return VK_ERROR_INITIALIZATION_FAILED;
    gipa = l->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    l->u.pLayerInfo = l->u.pLayerInfo->pNext;
    PFN_vkCreateInstance creer = (PFN_vkCreateInstance)gipa(VK_NULL_HANDLE, "vkCreateInstance");
    return creer(ci, a, o);
}
static VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL GIPA(VkInstance i, const char *n) {
    F("vkGetInstanceProcAddr", GIPA)
    F("vkCreateInstance", creer_instance)
    F("vkCreateDevice", creer_peripherique)
    F("vkGetDeviceProcAddr", GDPA)
    F("vkSetDebugUtilsObjectNameEXT", nommer)
    F("vkGetPhysicalDeviceMemoryProperties", memoire_declaree)
    F("vkGetPhysicalDeviceMemoryProperties2", memoire_declaree2) F("vkGetPhysicalDeviceMemoryProperties2KHR", memoire_declaree2)
    F("vkGetPhysicalDeviceSurfacePresentModesKHR", modes)
    F("vkGetPhysicalDeviceSurfaceFormatsKHR", formats)
    F("vkGetPhysicalDeviceSurfaceCapabilitiesKHR", capacites)
    F("vkGetPhysicalDeviceSurfaceSupportKHR", presentable)
    return gipa ? gipa(i, n) : NULL;
}
__attribute__((visibility("default"))) VKAPI_ATTR VkResult VKAPI_CALL vkNegotiateLoaderLayerInterfaceVersion(VkNegotiateLayerInterface *v) {
    v->loaderLayerInterfaceVersion = 2;
    v->pfnGetInstanceProcAddr = GIPA;
    v->pfnGetDeviceProcAddr = GDPA;
    v->pfnGetPhysicalDeviceProcAddr = NULL;
    return VK_SUCCESS;
}
