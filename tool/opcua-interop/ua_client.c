/* An open62541 client for the opt-in interop test of the `opcua` link's
 * server kind (links/opcua/tests/interop.rs, docs/opcua.md section 8):
 *
 *   ua_client <url> <user> <password> <namespace uri> <string id> <double> [secure]
 *
 * Connects as <user> (security None: loopback only; with `secure`
 * Basic256Sha256 SignAndEncrypt under a certificate made for the run, the
 * server's certificate taken as it comes), finds the index of
 * <namespace uri>, reads the Double of node <string id>, writes <double>,
 * reads it again, browses the Objects folder and prints one line per step:
 *
 *   read <value>
 *   write <status>
 *   reread <value>
 *   browse <display name> ...
 *
 * Exit 0 when every step answered Good. Built by build.sh. */

#include <open62541/client_config_default.h>
#include <open62541/client_highlevel.h>
#include <open62541/plugin/certificategroup_default.h>
#include <open62541/plugin/create_certificate.h>
#include <open62541/plugin/log_stdout.h>
#include <stdio.h>
#include <stdlib.h>

static int read_double(UA_Client *c, UA_NodeId id, double *out) {
    UA_Variant v;
    UA_Variant_init(&v);
    UA_StatusCode rc = UA_Client_readValueAttribute(c, id, &v);
    int ok = rc == UA_STATUSCODE_GOOD && UA_Variant_hasScalarType(&v, &UA_TYPES[UA_TYPES_DOUBLE]);
    if(ok)
        *out = *(UA_Double *)v.data;
    else
        printf("read failed: %s\n", UA_StatusCode_name(rc));
    UA_Variant_clear(&v);
    return ok;
}

int main(int argc, char *argv[]) {
    if(argc != 7 && argc != 8) {
        fprintf(stderr, "usage: %s url user password ns_uri string_id double [secure]\n", argv[0]);
        return 2;
    }
    UA_Client *c = UA_Client_new();
    UA_ClientConfig *cfg = UA_Client_getConfig(c);
    UA_ClientConfig_setDefault(cfg);
    if(argc == 8) {
        UA_String subject[2] = {UA_STRING_STATIC("O=WYRM interop"),
                                UA_STRING_STATIC("CN=ua_client")};
        UA_String alt[2] = {UA_STRING_STATIC("DNS:localhost"),
                            UA_STRING_STATIC("URI:urn:open62541.unconfigured.application")};
        UA_ByteString key = UA_BYTESTRING_NULL, cert = UA_BYTESTRING_NULL;
        UA_StatusCode rc = UA_CreateCertificate(UA_Log_Stdout, subject, 2, alt, 2,
                                                UA_CERTIFICATEFORMAT_DER, NULL, &key, &cert);
        if(rc == UA_STATUSCODE_GOOD)
            rc = UA_ClientConfig_setDefaultEncryption(cfg, cert, key, NULL, 0, NULL, 0);
        UA_ByteString_clear(&cert);
        UA_ByteString_clear(&key);
        if(rc != UA_STATUSCODE_GOOD) {
            printf("certificate failed: %s\n", UA_StatusCode_name(rc));
            UA_Client_delete(c);
            return 1;
        }
        /* the test's server makes its certificate at its first start */
        cfg->certificateVerification.clear(&cfg->certificateVerification);
        UA_CertificateGroup_AcceptAll(&cfg->certificateVerification);
        cfg->securityMode = UA_MESSAGESECURITYMODE_SIGNANDENCRYPT;
        cfg->securityPolicyUri =
            UA_String_fromChars("http://opcfoundation.org/UA/SecurityPolicy#Basic256Sha256");
    } else {
        /* security None: the test's server listens on the loopback */
        cfg->allowNonePolicyPassword = true;
    }
    UA_StatusCode rc = UA_Client_connectUsername(c, argv[1], argv[2], argv[3]);
    if(rc != UA_STATUSCODE_GOOD) {
        printf("connect failed: %s\n", UA_StatusCode_name(rc));
        UA_Client_delete(c);
        return 1;
    }
    UA_String uri = UA_STRING(argv[4]);
    UA_UInt16 ns = 0;
    rc = UA_Client_NamespaceGetIndex(c, &uri, &ns);
    if(rc != UA_STATUSCODE_GOOD) {
        printf("namespace failed: %s\n", UA_StatusCode_name(rc));
        UA_Client_delete(c);
        return 1;
    }
    UA_NodeId id = UA_NODEID_STRING(ns, argv[5]);
    double x = 0;
    if(!read_double(c, id, &x)) {
        UA_Client_delete(c);
        return 1;
    }
    printf("read %g\n", x);
    UA_Double w = atof(argv[6]);
    UA_Variant v;
    UA_Variant_setScalar(&v, &w, &UA_TYPES[UA_TYPES_DOUBLE]);
    rc = UA_Client_writeValueAttribute(c, id, &v);
    printf("write %s\n", UA_StatusCode_name(rc));
    int ok = rc == UA_STATUSCODE_GOOD;
    if(ok && read_double(c, id, &x))
        printf("reread %g\n", x);
    else
        ok = 0;
    UA_BrowseRequest req;
    UA_BrowseRequest_init(&req);
    UA_BrowseDescription d;
    UA_BrowseDescription_init(&d);
    d.nodeId = UA_NODEID_NUMERIC(0, UA_NS0ID_OBJECTSFOLDER);
    d.resultMask = UA_BROWSERESULTMASK_ALL;
    req.nodesToBrowse = &d;
    req.nodesToBrowseSize = 1;
    UA_BrowseResponse res = UA_Client_Service_browse(c, req);
    printf("browse");
    for(size_t i = 0; i < res.resultsSize; i++)
        for(size_t j = 0; j < res.results[i].referencesSize; j++) {
            UA_LocalizedText *t = &res.results[i].references[j].displayName;
            printf(" %.*s", (int)t->text.length, t->text.data);
        }
    printf("\n");
    UA_BrowseResponse_clear(&res);
    UA_Client_disconnect(c);
    UA_Client_delete(c);
    return ok ? 0 : 1;
}
