package app.timetrace;

import static org.junit.Assert.*;

import java.util.*;
import org.json.*;
import org.junit.Test;

public class AndroidRegressionTest {
  @Test
  public void chromeRedirectsUseOneBudgetForTheDomainRule() {
    Map<String, Long> saved = new HashMap<>();
    Passes passes = new Passes(saved, saved::put);
    String domain = Passes.scope("@example.com");
    passes.grant("chrome", domain, 60000);
    passes.foreground("chrome", "www.example.com", 0);
    passes.foreground("chrome", "example.com", 1000);
    passes.foreground("chrome", "m.example.com", 2000);
    passes.foreground("chrome", "otherexample.com", 3000);
    passes.foreground("chrome", "example.com", 50000);
    assertEquals(Long.valueOf(57000), saved.get("chrome/example.com"));
    assertTrue(passes.allows("chrome", domain));
    assertFalse(passes.allows("chrome", "otherexample.com"));
    assertFalse(passes.allows("chrome", ""));
  }

  @Test
  public void chromeDoesNotPromptForTransientRedirectOrExistingPass() {
    BlockGate gate = new BlockGate();
    assertFalse(gate.ready(1, "chrome", "example.com", "@example.com", false, 0));
    assertFalse(gate.ready(1, "chrome", "example.com", "@example.com", false, 400));
    assertFalse(gate.ready(1, "chrome", "other.com", null, false, 600));
    assertFalse(gate.ready(1, "chrome", "example.com", "@example.com", false, 900));
    assertFalse(gate.ready(1, "chrome", "example.com", "@example.com", true, 2000));
    assertFalse(gate.ready(1, "chrome", "example.com", "@example.com", false, 3000));
    assertTrue(gate.ready(1, "chrome", "example.com", "@example.com", false, 3800));
  }

  @Test
  public void resumeWithTenMinutesLeftNeverShowsEvenOneFrame() {
    Passes passes = new Passes(Collections.emptyMap(), (k, v) -> {});
    BlockGate gate = new BlockGate();
    passes.grant("video", "", 900000);
    for (int t = 0; t < 300000; t += 1000) passes.foreground("video", "", t);
    passes.foreground("home", "", 300000);
    for (int t = 0; t < 600000; t += 500) {
      long now = 3600000L + t;
      passes.foreground("video", "", now);
      assertTrue(passes.allows("video", ""));
      assertFalse(gate.ready(12, "video", "", ":video", passes.allows("video", ""), now));
    }
    passes.foreground("video", "", 4200000);
    assertFalse(passes.allows("video", ""));
    assertFalse(gate.ready(12, "video", "", ":video", false, 4200000));
    assertTrue(gate.ready(12, "video", "", ":video", false, 4200300));
  }

  @Test
  public void transitionsAndLateGrantsCancelPendingOverlay() {
    BlockGate gate = new BlockGate();
    assertFalse(gate.ready(1, "video", "", ":video", false, 100));
    assertFalse(gate.ready(2, "video", "", ":video", false, 400));
    assertFalse(gate.ready(2, "video", "", ":video", true, 700));
    assertFalse(gate.ready(2, "video", "", ":video", false, 1000));
    gate.cancel();
    assertFalse(gate.ready(2, "video", "", ":video", false, 1300));
  }

  @Test
  public void minuteSurvivesHomeSleepAndServiceRestart() {
    Map<String, Long> saved = new HashMap<>();
    Passes passes = new Passes(saved, saved::put);
    passes.grant("video", "", 60000);
    for (int i = 0; i < 15; i++) passes.foreground("video", "", i * 1000L);
    passes.foreground("home", "", 15000);
    passes.foreground("", "", 300000);
    assertEquals(Long.valueOf(45000), saved.get("video/"));
    passes = new Passes(saved, saved::put);
    for (int i = 0; i < 45; i++) {
      passes.foreground("video", "", 600000 + i * 1000L);
      assertTrue(passes.allows("video", ""));
    }
    passes.foreground("video", "", 645000);
    assertFalse(passes.allows("video", ""));
  }

  @Test
  public void sitePassIsIndependentOfOtherSitesAndRules() {
    Passes p = new Passes(Collections.emptyMap(), (k, v) -> {});
    p.grant("browser", "a.com", 1000);
    p.foreground("browser", "b.com", 0);
    p.foreground("browser", "b.com", 5000);
    p.revoke("@b.com", Collections.emptySet());
    assertTrue(p.allows("browser", "a.com"));
    assertFalse(p.allows("browser", "b.com"));
    p.revoke("@a.com", Collections.emptySet());
    assertFalse(p.allows("browser", "a.com"));
  }

  private Plan parse(String json) throws JSONException {
    return new Plan(
        new JSONObject(json),
        Collections.singletonMap("com.video", "TikTok"),
        Collections.singletonMap("#Видео", Collections.singleton("com.video")),
        false,
        false,
        Collections.emptySet(),
        35);
  }

  @Test
  public void changeMinutesWithoutReplacingGroup() throws JSONException {
    Plan p = parse("{limits:[{id:'#Видео',minutes:'15'}]}");
    assertEquals(Collections.singleton("com.video"), p.groups.get("#Видео"));
    assertEquals(Integer.valueOf(15), p.limits.get("#Видео"));
  }

  @Test
  public void resolveAppLabelAndKeepValidation() throws JSONException {
    Plan p =
        parse(
            "{limits:[{id:'TikTok',minutes:10.0}],enabled:true,selection:{all:false,apps:['TikTok']}}");
    assertTrue(p.limits.containsKey(":com.video"));
    assertEquals(Collections.singleton("com.video"), p.apps);
    for (String invalid :
        Arrays.asList(
            "{limits:[{id:'TikTok',minutes:1.5}]}",
            "{limits:[{id:'Unknown',minutes:10}]}",
            "{limits:[{id:'TikTok',minutes:1441}]}",
            "{focus:'study',enabled:true}",
            "{auto:'yes'}",
            "{seconds:21}")) {
      assertThrows(JSONException.class, () -> parse(invalid));
    }
  }
}
