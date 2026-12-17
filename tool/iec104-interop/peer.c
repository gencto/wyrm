/*
 * iec-peer: the other side of the iec104 link's interop tests
 * (links/iec104/tests/interop.rs), on lib60870-C 2.4.
 *
 * lib60870-C is GPLv3 (or commercial) and is never a dependency of WYRM
 * or vendored into this repository: this file is built against a local
 * clone for the tests only, and the binary it makes is never
 * distributed. See README.md beside it.
 *
 *   iec-peer server <port> [--ca N] [--single-group]
 *            [--tls ca.pem cert.pem key.pem]
 *   iec-peer client <host> <port> [--tls ca.pem cert.pem key.pem]
 *   iec-peer slave101 <serial> unbalanced|balanced <link_addr>
 *            <link_addr_size> <cot> <ca_size> <ioa_size> [--ca N]
 *            [--other <the controlling station's link address, balanced>]
 *
 * Every line it prints is one event: READY, CONNECTED, STARTDT_CON,
 * CLOSED, LINK <state>, GI, CI, SYNC, READ, CMD <type> ioa=… sel=… v=… ca=…, and
 * RX <type> cot=… neg=… ca=… ioa=… v=… for each received object (client).
 * Lines on stdin drive it (see `server_line`, `client_line`).
 */

#include <poll.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "cs101_slave.h"
#include "cs104_connection.h"
#include "cs104_slave.h"
#include "hal_serial.h"
#include "hal_thread.h"
#include "hal_time.h"
#ifdef WITH_TLS
#include "tls_config.h"
#endif

/* ---- the station's points ---- */

struct point {
    TypeID type;
    int ioa;
    double v;
};

static struct point points[] = {
    {M_SP_NA_1, 1001, 1},     {M_DP_NA_1, 2001, 2},   {M_ST_NA_1, 3001, -5},
    {M_BO_NA_1, 3501, 0xA5},  {M_ME_NA_1, 4001, 0.5}, {M_ME_NB_1, 4101, 215},
    {M_ME_NC_1, 4201, 21.5},  {M_IT_NA_1, 5001, 1234},
};
#define NPOINTS ((int) (sizeof(points) / sizeof(points[0])))

/* command IOA → the monitored IOA it moves */
static const int commands[][2] = {{6001, 1001}, {6002, 2001}, {6101, 4201}, {6102, 4101}};

static int station_ca = 1;

static struct point*
point_at(int ioa)
{
    for (int i = 0; i < NPOINTS; i++)
        if (points[i].ioa == ioa)
            return &points[i];
    return NULL;
}

/* A new information object of `p` (time tagged when `ms` is not 0). */
static InformationObject
object_of(const struct point* p, uint64_t ms)
{
    struct sCP56Time2a t;
    CP56Time2a_createFromMsTimestamp(&t, ms);
    switch (p->type) {
    case M_SP_NA_1:
        if (ms)
            return (InformationObject) SinglePointWithCP56Time2a_create(NULL, p->ioa, p->v != 0,
                                                                         IEC60870_QUALITY_GOOD, &t);
        return (InformationObject) SinglePointInformation_create(NULL, p->ioa, p->v != 0, IEC60870_QUALITY_GOOD);
    case M_DP_NA_1:
        return (InformationObject) DoublePointInformation_create(NULL, p->ioa, (DoublePointValue) (int) p->v,
                                                                 IEC60870_QUALITY_GOOD);
    case M_ST_NA_1:
        return (InformationObject) StepPositionInformation_create(NULL, p->ioa, (int) p->v, false,
                                                                  IEC60870_QUALITY_GOOD);
    case M_BO_NA_1:
        return (InformationObject) BitString32_create(NULL, p->ioa, (uint32_t) p->v);
    case M_ME_NA_1:
        return (InformationObject) MeasuredValueNormalized_create(NULL, p->ioa, (float) p->v, IEC60870_QUALITY_GOOD);
    case M_ME_NB_1:
        return (InformationObject) MeasuredValueScaled_create(NULL, p->ioa, (int) p->v, IEC60870_QUALITY_GOOD);
    case M_ME_NC_1:
        if (ms)
            return (InformationObject) MeasuredValueShortWithCP56Time2a_create(NULL, p->ioa, (float) p->v,
                                                                               IEC60870_QUALITY_GOOD, &t);
        return (InformationObject) MeasuredValueShort_create(NULL, p->ioa, (float) p->v, IEC60870_QUALITY_GOOD);
    case M_IT_NA_1: {
        BinaryCounterReading bcr = BinaryCounterReading_create(NULL, (int32_t) p->v, 0, false, false, false);
        InformationObject io = (InformationObject) IntegratedTotals_create(NULL, p->ioa, bcr);
        BinaryCounterReading_destroy(bcr);
        return io;
    }
    default:
        return NULL;
    }
}

static CS101_ASDU
asdu_of(CS101_AppLayerParameters al, const struct point* p, CS101_CauseOfTransmission cot, uint64_t ms)
{
    CS101_ASDU a = CS101_ASDU_create(al, false, cot, 0, station_ca, false, false);
    InformationObject io = object_of(p, ms);
    CS101_ASDU_addInformationObject(a, io);
    InformationObject_destroy(io);
    return a;
}

/* ---- printing what came ---- */

static void
print_object(CS101_ASDU asdu, InformationObject io)
{
    TypeID t = CS101_ASDU_getTypeID(asdu);
    printf("RX %s cot=%d neg=%d ca=%d ioa=%d v=", TypeID_toString(t), (int) CS101_ASDU_getCOT(asdu),
           CS101_ASDU_isNegative(asdu) ? 1 : 0, CS101_ASDU_getCA(asdu), InformationObject_getObjectAddress(io));
    switch (t) {
    case M_SP_NA_1: case M_SP_TB_1:
        printf("%d", SinglePointInformation_getValue((SinglePointInformation) io));
        break;
    case M_DP_NA_1: case M_DP_TB_1:
        printf("%d", (int) DoublePointInformation_getValue((DoublePointInformation) io));
        break;
    case M_ST_NA_1: case M_ST_TB_1:
        printf("%d", StepPositionInformation_getValue((StepPositionInformation) io));
        break;
    case M_BO_NA_1: case M_BO_TB_1:
        printf("%u", (unsigned) BitString32_getValue((BitString32) io));
        break;
    case M_ME_NA_1: case M_ME_TD_1:
        printf("%g", MeasuredValueNormalized_getValue((MeasuredValueNormalized) io));
        break;
    case M_ME_NB_1: case M_ME_TE_1:
        printf("%d", MeasuredValueScaled_getValue((MeasuredValueScaled) io));
        break;
    case M_ME_NC_1: case M_ME_TF_1:
        printf("%g", MeasuredValueShort_getValue((MeasuredValueShort) io));
        break;
    case M_IT_NA_1: case M_IT_TB_1:
        printf("%d", BinaryCounterReading_getValue(IntegratedTotals_getBCR((IntegratedTotals) io)));
        break;
    case C_SC_NA_1: case C_SC_TA_1:
        printf("%d", SingleCommand_getState((SingleCommand) io));
        break;
    case C_DC_NA_1: case C_DC_TA_1:
        printf("%d", DoubleCommand_getState((DoubleCommand) io));
        break;
    case C_SE_NB_1: case C_SE_TB_1:
        printf("%d", SetpointCommandScaled_getValue((SetpointCommandScaled) io));
        break;
    case C_SE_NC_1: case C_SE_TC_1:
        printf("%g", SetpointCommandShort_getValue((SetpointCommandShort) io));
        break;
    default:
        printf("-");
    }
    printf("\n");
}

static void
print_asdu(CS101_ASDU asdu)
{
    int n = CS101_ASDU_getNumberOfElements(asdu);
    if (n == 0)
        printf("RX %s cot=%d neg=%d ca=%d ioa=- v=-\n", TypeID_toString(CS101_ASDU_getTypeID(asdu)),
               (int) CS101_ASDU_getCOT(asdu), CS101_ASDU_isNegative(asdu) ? 1 : 0, CS101_ASDU_getCA(asdu));
    for (int i = 0; i < n; i++) {
        InformationObject io = CS101_ASDU_getElement(asdu, i);
        if (io) {
            print_object(asdu, io);
            InformationObject_destroy(io);
        }
    }
}

/* ---- the station's handlers (CS104 and CS101 alike) ---- */

static bool
on_interrogation(void* p, IMasterConnection c, CS101_ASDU asdu, uint8_t qoi)
{
    printf("GI ca=%d qoi=%d\n", CS101_ASDU_getCA(asdu), qoi);
    if (CS101_ASDU_getCA(asdu) != station_ca && CS101_ASDU_getCA(asdu) != 0xFFFF) {
        CS101_ASDU_setCOT(asdu, CS101_COT_UNKNOWN_CA);
        CS101_ASDU_setNegative(asdu, true);
        IMasterConnection_sendASDU(c, asdu);
        return true;
    }
    IMasterConnection_sendACT_CON(c, asdu, false);
    if (qoi == IEC60870_QOI_STATION) {
        CS101_AppLayerParameters al = IMasterConnection_getApplicationLayerParameters(c);
        for (int i = 0; i < NPOINTS; i++) {
            if (points[i].type == M_IT_NA_1)
                continue;
            CS101_ASDU a = asdu_of(al, &points[i], CS101_COT_INTERROGATED_BY_STATION, 0);
            IMasterConnection_sendASDU(c, a);
            CS101_ASDU_destroy(a);
        }
    }
    IMasterConnection_sendACT_TERM(c, asdu);
    return true;
}

static bool
on_counter(void* p, IMasterConnection c, CS101_ASDU asdu, QualifierOfCIC qcc)
{
    printf("CI ca=%d qcc=%d\n", CS101_ASDU_getCA(asdu), (int) qcc);
    IMasterConnection_sendACT_CON(c, asdu, false);
    CS101_AppLayerParameters al = IMasterConnection_getApplicationLayerParameters(c);
    CS101_ASDU a = asdu_of(al, point_at(5001), CS101_COT_REQUESTED_BY_GENERAL_COUNTER, 0);
    IMasterConnection_sendASDU(c, a);
    CS101_ASDU_destroy(a);
    IMasterConnection_sendACT_TERM(c, asdu);
    return true;
}

static bool
on_read(void* p, IMasterConnection c, CS101_ASDU asdu, int ioa)
{
    printf("READ ioa=%d\n", ioa);
    struct point* pt = point_at(ioa);
    if (!pt) {
        CS101_ASDU_setCOT(asdu, CS101_COT_UNKNOWN_IOA);
        CS101_ASDU_setNegative(asdu, true);
        IMasterConnection_sendASDU(c, asdu);
        return true;
    }
    CS101_ASDU a = asdu_of(IMasterConnection_getApplicationLayerParameters(c), pt, CS101_COT_REQUEST, 0);
    IMasterConnection_sendASDU(c, a);
    CS101_ASDU_destroy(a);
    return true;
}

static bool
on_sync(void* p, IMasterConnection c, CS101_ASDU asdu, CP56Time2a t)
{
    printf("SYNC ms=%llu\n", (unsigned long long) CP56Time2a_toMsTimestamp(t));
    return true;
}

static bool
on_asdu(void* p, IMasterConnection c, CS101_ASDU asdu)
{
    TypeID t = CS101_ASDU_getTypeID(asdu);
    if (t != C_SC_NA_1 && t != C_DC_NA_1 && t != C_SE_NB_1 && t != C_SE_NC_1 && t != C_SC_TA_1 && t != C_DC_TA_1)
        return false;
    InformationObject io = CS101_ASDU_getElement(asdu, 0);
    if (!io)
        return true;
    int ioa = InformationObject_getObjectAddress(io);
    bool sel = false;
    double v = 0;
    switch (t) {
    case C_SC_NA_1: case C_SC_TA_1:
        sel = SingleCommand_isSelect((SingleCommand) io);
        v = SingleCommand_getState((SingleCommand) io);
        break;
    case C_DC_NA_1: case C_DC_TA_1:
        sel = DoubleCommand_isSelect((DoubleCommand) io);
        v = DoubleCommand_getState((DoubleCommand) io);
        break;
    case C_SE_NB_1:
        sel = SetpointCommandScaled_isSelect((SetpointCommandScaled) io);
        v = SetpointCommandScaled_getValue((SetpointCommandScaled) io);
        break;
    default:
        sel = SetpointCommandShort_isSelect((SetpointCommandShort) io);
        v = SetpointCommandShort_getValue((SetpointCommandShort) io);
    }
    InformationObject_destroy(io);
    printf("CMD %s ioa=%d sel=%d v=%g ca=%d cot=%d\n", TypeID_toString(t), ioa, sel, v, CS101_ASDU_getCA(asdu),
           (int) CS101_ASDU_getCOT(asdu));
    int moves = 0;
    for (unsigned i = 0; i < sizeof(commands) / sizeof(commands[0]); i++)
        if (commands[i][0] == ioa)
            moves = commands[i][1];
    if (CS101_ASDU_getCOT(asdu) != CS101_COT_ACTIVATION) {
        CS101_ASDU_setCOT(asdu, CS101_COT_UNKNOWN_COT);
        CS101_ASDU_setNegative(asdu, true);
        IMasterConnection_sendASDU(c, asdu);
        return true;
    }
    if (!moves) {
        CS101_ASDU_setCOT(asdu, CS101_COT_UNKNOWN_IOA);
        CS101_ASDU_setNegative(asdu, true);
        IMasterConnection_sendASDU(c, asdu);
        return true;
    }
    IMasterConnection_sendACT_CON(c, asdu, false);
    if (sel)
        return true;
    struct point* pt = point_at(moves);
    pt->v = v;
    IMasterConnection_sendACT_TERM(c, asdu);
    CS101_ASDU a = asdu_of(IMasterConnection_getApplicationLayerParameters(c), pt, CS101_COT_RETURN_INFO_REMOTE, 0);
    IMasterConnection_sendASDU(c, a);
    CS101_ASDU_destroy(a);
    return true;
}

/* ---- stdin ---- */

/* One stdin line of a station: "set <ioa> <v>" (spontaneous),
 * "sett <ioa> <v> <ms>" (spontaneous with a CP56 time tag). */
typedef void (*Enqueue)(void* to, CS101_ASDU a, bool urgent);

static void
station_line(char* line, CS101_AppLayerParameters al, Enqueue enqueue, void* to)
{
    int ioa = 0;
    double v = 0;
    unsigned long long ms = 0;
    int n = 0;
    if (sscanf(line, "sett %d %lf %llu", &ioa, &v, &ms) == 3 || (n = sscanf(line, "set %d %lf", &ioa, &v)) == 2) {
        struct point* pt = point_at(ioa);
        if (!pt) {
            printf("ERR no point %d\n", ioa);
            return;
        }
        pt->v = v;
        CS101_ASDU a = asdu_of(al, pt, CS101_COT_SPONTANEOUS, ms);
        enqueue(to, a, pt->type == M_SP_NA_1);
        CS101_ASDU_destroy(a);
        printf("SENT ioa=%d\n", ioa);
    }
}

static bool
stdin_line(char* buf, size_t len, int wait_ms)
{
    struct pollfd fd = {0, POLLIN, 0};
    if (poll(&fd, 1, wait_ms) <= 0)
        return false;
    if (!fgets(buf, (int) len, stdin))
        exit(0);
    return true;
}

/* ---- TLS ---- */

static void __attribute__((unused))
no_tls(void)
{
    fprintf(stderr, "built without TLS (-DWITH_TLS and lib60870 with mbedtls)\n");
    exit(3);
}

#ifdef WITH_TLS
static void
on_tls_event(void* p, TLSEventLevel level, int code, const char* msg, TLSConnection con)
{
    printf("TLS level=%d code=%d %s\n", (int) level, code, msg);
}

static TLSConfiguration
tls_of(char** argv, bool client)
{
    TLSConfiguration t = TLSConfiguration_create();
    TLSConfiguration_setEventHandler(t, on_tls_event, NULL);
    if (client)
        TLSConfiguration_setClientMode(t);
    TLSConfiguration_setChainValidation(t, true);
    TLSConfiguration_setAllowOnlyKnownCertificates(t, false);
    TLSConfiguration_setMinTlsVersion(t, TLS_VERSION_TLS_1_2);
    /* lib60870 holds every key to 1024 bits by default, EC keys too: a
     * P-256 certificate (what rcgen makes) needs the limit lowered. */
    TLSConfiguration_setMinimumKeyLength(t, 256);
    if (!TLSConfiguration_addCACertificateFromFile(t, argv[0]) ||
        !TLSConfiguration_setOwnCertificateFromFile(t, argv[1]) ||
        !TLSConfiguration_setOwnKeyFromFile(t, argv[2], NULL)) {
        fprintf(stderr, "TLS files not read\n");
        exit(2);
    }
    return t;
}
#endif

/* ---- CS104 server ---- */

static void
enqueue104(void* to, CS101_ASDU a, bool urgent)
{
    CS104_Slave_enqueueASDU((CS104_Slave) to, a);
}

static void
on_peer(void* p, IMasterConnection c, CS104_PeerConnectionEvent e)
{
    static const char* names[] = {"CONNECTED", "CLOSED", "ACTIVATED", "DEACTIVATED"};
    if ((int) e >= 0 && (int) e < 4)
        printf("%s\n", names[e]);
}

static int
server(int argc, char** argv)
{
    int port = atoi(argv[0]);
    CS104_Slave s = NULL;
    CS104_ServerMode mode = CS104_MODE_CONNECTION_IS_REDUNDANCY_GROUP;
    for (int i = 1; i < argc; i++) {
        if (!strcmp(argv[i], "--single-group"))
            mode = CS104_MODE_SINGLE_REDUNDANCY_GROUP;
        else if (!strcmp(argv[i], "--ca") && i + 1 < argc)
            station_ca = atoi(argv[++i]);
        else if (!strcmp(argv[i], "--tls") && i + 3 < argc) {
#ifdef WITH_TLS
            s = CS104_Slave_createSecure(100, 100, tls_of(&argv[i + 1], false));
            i += 3;
#else
            no_tls();
#endif
        }
    }
    if (!s)
        s = CS104_Slave_create(100, 100);
    CS104_Slave_setLocalAddress(s, "127.0.0.1");
    CS104_Slave_setLocalPort(s, port);
    CS104_Slave_setServerMode(s, mode);
    CS104_Slave_setInterrogationHandler(s, on_interrogation, NULL);
    CS104_Slave_setCounterInterrogationHandler(s, on_counter, NULL);
    CS104_Slave_setReadHandler(s, on_read, NULL);
    CS104_Slave_setClockSyncHandler(s, on_sync, NULL);
    CS104_Slave_setASDUHandler(s, on_asdu, NULL);
    CS104_Slave_setConnectionEventHandler(s, on_peer, NULL);
    CS104_Slave_start(s);
    if (!CS104_Slave_isRunning(s)) {
        fprintf(stderr, "not listening\n");
        return 1;
    }
    printf("READY\n");
    char line[256];
    for (;;)
        if (stdin_line(line, sizeof line, 1000))
            station_line(line, CS104_Slave_getAppLayerParameters(s), enqueue104, s);
}

/* ---- CS104 client ---- */

static void
on_connection(void* p, CS104_Connection c, CS104_ConnectionEvent e)
{
    switch (e) {
    case CS104_CONNECTION_OPENED: printf("CONNECTED\n"); break;
    case CS104_CONNECTION_CLOSED: printf("CLOSED\n"); break;
    case CS104_CONNECTION_FAILED: printf("FAILED\n"); break;
    case CS104_CONNECTION_STARTDT_CON_RECEIVED: printf("STARTDT_CON\n"); break;
    case CS104_CONNECTION_STOPDT_CON_RECEIVED: printf("STOPDT_CON\n"); break;
    }
}

static bool
on_received(void* p, int address, CS101_ASDU asdu)
{
    print_asdu(asdu);
    return true;
}

/* One stdin line of the client:
 *   gi <ca> | ci <ca> | read <ca> <ioa> | sync <ca> | startdt | stopdt
 *   sc <ca> <ioa> <0|1> <sel> | dc <ca> <ioa> <1|2> <sel>
 *   sf <ca> <ioa> <v> <sel> | sn <ca> <ioa> <v> <sel> */
static void
client_line(CS104_Connection c, char* line)
{
    int ca = 0, ioa = 0, sel = 0;
    double v = 0;
    InformationObject io = NULL;
    if (sscanf(line, "gi %d", &ca) == 1)
        CS104_Connection_sendInterrogationCommand(c, CS101_COT_ACTIVATION, ca, IEC60870_QOI_STATION);
    else if (sscanf(line, "ci %d", &ca) == 1)
        CS104_Connection_sendCounterInterrogationCommand(c, CS101_COT_ACTIVATION, ca, IEC60870_QCC_RQT_GENERAL);
    else if (sscanf(line, "read %d %d", &ca, &ioa) == 2)
        CS104_Connection_sendReadCommand(c, ca, ioa);
    else if (sscanf(line, "sync %d", &ca) == 1) {
        struct sCP56Time2a t;
        CP56Time2a_createFromMsTimestamp(&t, Hal_getTimeInMs());
        CS104_Connection_sendClockSyncCommand(c, ca, &t);
    } else if (!strncmp(line, "startdt", 7))
        CS104_Connection_sendStartDT(c);
    else if (!strncmp(line, "stopdt", 6))
        CS104_Connection_sendStopDT(c);
    else if (sscanf(line, "sc %d %d %lf %d", &ca, &ioa, &v, &sel) == 4)
        io = (InformationObject) SingleCommand_create(NULL, ioa, v != 0, sel != 0, 0);
    else if (sscanf(line, "dc %d %d %lf %d", &ca, &ioa, &v, &sel) == 4)
        io = (InformationObject) DoubleCommand_create(NULL, ioa, (int) v, sel != 0, 0);
    else if (sscanf(line, "sf %d %d %lf %d", &ca, &ioa, &v, &sel) == 4)
        io = (InformationObject) SetpointCommandShort_create(NULL, ioa, (float) v, sel != 0, 0);
    else if (sscanf(line, "sn %d %d %lf %d", &ca, &ioa, &v, &sel) == 4)
        io = (InformationObject) SetpointCommandScaled_create(NULL, ioa, (int) v, sel != 0, 0);
    else if (!strncmp(line, "quit", 4))
        exit(0);
    if (io) {
        CS104_Connection_sendProcessCommandEx(c, CS101_COT_ACTIVATION, ca, io);
        InformationObject_destroy(io);
    }
    printf("DONE %s", line);
}

static int
client(int argc, char** argv)
{
    CS104_Connection c = NULL;
    for (int i = 2; i < argc; i++) {
        if (!strcmp(argv[i], "--tls") && i + 3 < argc) {
#ifdef WITH_TLS
            c = CS104_Connection_createSecure(argv[0], atoi(argv[1]), tls_of(&argv[i + 1], true));
            i += 3;
#else
            no_tls();
#endif
        }
    }
    if (!c)
        c = CS104_Connection_create(argv[0], atoi(argv[1]));
    CS104_Connection_setConnectionHandler(c, on_connection, NULL);
    CS104_Connection_setASDUReceivedHandler(c, on_received, NULL);
    if (!CS104_Connection_connect(c)) {
        printf("FAILED\n");
        return 1;
    }
    CS104_Connection_sendStartDT(c);
    char line[256];
    for (;;)
        if (stdin_line(line, sizeof line, 1000))
            client_line(c, line);
}

/* ---- CS101 slave ---- */

static void
enqueue101(void* to, CS101_ASDU a, bool urgent)
{
    if (urgent)
        CS101_Slave_enqueueUserDataClass1((CS101_Slave) to, a);
    else
        CS101_Slave_enqueueUserDataClass2((CS101_Slave) to, a);
}

static void
on_link_state(void* p, int address, LinkLayerState s)
{
    static const char* names[] = {"IDLE", "ERROR", "BUSY", "AVAILABLE"};
    if ((int) s >= 0 && (int) s < 4)
        printf("LINK %s\n", names[s]);
}

static void
on_reset_cu(void* p)
{
    printf("RESET_CU\n");
}

static int
slave101(int argc, char** argv)
{
    if (argc < 7) {
        fprintf(stderr, "slave101 <serial> unbalanced|balanced <addr> <addr_size> <cot> <ca> <ioa>\n");
        return 2;
    }
    int other = atoi(argv[2]);
    for (int i = 7; i < argc; i++)
        if (!strcmp(argv[i], "--ca") && i + 1 < argc)
            station_ca = atoi(argv[++i]);
        else if (!strcmp(argv[i], "--other") && i + 1 < argc)
            other = atoi(argv[++i]);
    bool balanced = !strcmp(argv[1], "balanced");
    SerialPort port = SerialPort_create(argv[0], 9600, 8, 'E', 1);
    if (!port || !SerialPort_open(port)) {
        fprintf(stderr, "serial port not opened\n");
        return 1;
    }
    CS101_Slave s = CS101_Slave_create(port, NULL, NULL,
                                       balanced ? IEC60870_LINK_LAYER_BALANCED : IEC60870_LINK_LAYER_UNBALANCED);
    int addr = atoi(argv[2]);
    CS101_Slave_setLinkLayerAddress(s, addr);
    CS101_Slave_setLinkLayerAddressOtherStation(s, other);
    CS101_AppLayerParameters al = CS101_Slave_getAppLayerParameters(s);
    al->sizeOfCOT = atoi(argv[4]);
    al->sizeOfCA = atoi(argv[5]);
    al->sizeOfIOA = atoi(argv[6]);
    LinkLayerParameters ll = CS101_Slave_getLinkLayerParameters(s);
    ll->addressLength = atoi(argv[3]);
    ll->timeoutForAck = 500;
    CS101_Slave_setInterrogationHandler(s, on_interrogation, NULL);
    CS101_Slave_setCounterInterrogationHandler(s, on_counter, NULL);
    CS101_Slave_setReadHandler(s, on_read, NULL);
    CS101_Slave_setClockSyncHandler(s, on_sync, NULL);
    CS101_Slave_setASDUHandler(s, on_asdu, NULL);
    CS101_Slave_setResetCUHandler(s, on_reset_cu, NULL);
    CS101_Slave_setLinkLayerStateChanged(s, on_link_state, NULL);
    CS101_Slave_setIdleTimeout(s, 3000);
    printf("READY\n");
    char line[256];
    for (;;) {
        CS101_Slave_run(s);
        if (stdin_line(line, sizeof line, 1))
            station_line(line, al, enqueue101, s);
    }
}

int
main(int argc, char** argv)
{
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (argc >= 3 && !strcmp(argv[1], "server"))
        return server(argc - 2, argv + 2);
    if (argc >= 4 && !strcmp(argv[1], "client"))
        return client(argc - 2, argv + 2);
    if (argc >= 3 && !strcmp(argv[1], "slave101"))
        return slave101(argc - 2, argv + 2);
    fprintf(stderr, "usage: iec-peer server|client|slave101 …\n");
    return 2;
}
